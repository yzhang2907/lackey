//! hidapi transport for the AU05 vendor channel.
//!
//! One [`Transport`] corresponds to the receiver's interface 3 (usage page `0xFFFC`). All methods
//! are synchronous and blocking, designed to be called serially from one dedicated device thread;
//! never write to the device from a callback.
//!
//! Platform backends: Linux uses the pure Rust hidraw implementation (no libudev needed); macOS
//! uses IOKit (hidapi calls `IOHIDDeviceOpen` device by device, not the all-or-nothing
//! `IOHIDManagerOpen`); Windows uses native HID. Windows requires output reports to be as long as
//! the descriptor says, so a full 64 bytes always go on the wire.

#![forbid(unsafe_code)]

use std::ffi::CString;
use std::fmt;
use std::time::{Duration, Instant};

use halokey_i18n::tr;
use halokey_proto::frame::{self, Plaintext};
use halokey_proto::{keyconfig, status, Battery, KeyConfigReply, KeyEntry};

pub use hidapi::HidApi;

/// Transport errors.
#[derive(Debug)]
pub enum Error {
    /// Error reported by hidapi.
    Hid(hidapi::HidError),
    /// No vendor-channel interface of an AU05 receiver was found.
    NoDevice,
    /// No matching reply arrived within the given time.
    Timeout,
    /// Malformed reply.
    Protocol(halokey_proto::Error),
    /// The content read back after a write differs from what was written.
    ReadbackMismatch {
        /// The entries that were meant to be written.
        expected: Vec<KeyEntry>,
        /// The entries actually stored on the device.
        actual: Vec<KeyEntry>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Hid(e) => f.write_str(&tr!("HID 错误：{e}", "HID error: {e}", "HID エラー：{e}")),
            Error::NoDevice => f.write_str(&tr!(
                "没有找到 Vibe Key 接收器的厂商通道接口",
                "Vibe Key receiver not found (no vendor-channel interface)",
                "Vibe Key レシーバーが見つかりません（ベンダーチャネルのインターフェースがありません）"
            )),
            Error::Timeout => f.write_str(&tr!(
                "设备没有在限定时间内回复",
                "The device did not reply in time",
                "デバイスが時間内に応答しませんでした"
            )),
            Error::Protocol(e) => f.write_str(&tr!("协议错误：{e}", "Protocol error: {e}", "プロトコルエラー：{e}")),
            Error::ReadbackMismatch { expected, actual } => f.write_str(&tr!(
                "写入后读回不一致：期望 {expected:?}，实际 {actual:?}",
                "Read-back after write does not match: expected {expected:?}, got {actual:?}",
                "書き込み後の読み戻しが一致しません：期待値 {expected:?}、実際 {actual:?}"
            )),
        }
    }
}

impl std::error::Error for Error {}

impl From<hidapi::HidError> for Error {
    fn from(e: hidapi::HidError) -> Self {
        Error::Hid(e)
    }
}

impl From<halokey_proto::Error> for Error {
    fn from(e: halokey_proto::Error) -> Self {
        Error::Protocol(e)
    }
}

/// A vendor-channel interface that can be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceId {
    /// hidapi device path (a platform-specific opaque string).
    pub path: CString,
    /// USB serial number; tells receivers apart when there is more than one.
    pub serial: Option<String>,
    /// USB interface number; 3 for the vendor channel.
    pub interface: i32,
    /// Usage page; `0xFFFC` for the vendor channel. 0 on backends that cannot enumerate it.
    pub usage_page: u16,
}

impl DeviceId {
    fn from_info(info: &hidapi::DeviceInfo) -> DeviceId {
        DeviceId {
            path: info.path().to_owned(),
            serial: info.serial_number().map(str::to_owned),
            interface: info.interface_number(),
            usage_page: info.usage_page(),
        }
    }

    /// Whether this is the vendor channel: prefer the usage page, and fall back to the interface
    /// number on backends that cannot enumerate usage pages.
    fn is_vendor_channel(info: &hidapi::DeviceInfo) -> bool {
        info.vendor_id() == halokey_proto::VENDOR_ID
            && info.product_id() == halokey_proto::PRODUCT_ID
            && (info.usage_page() == halokey_proto::VENDOR_USAGE_PAGE
                || (info.usage_page() == 0 && info.interface_number() == 3))
    }
}

/// List all AU05 vendor-channel interfaces.
pub fn enumerate(api: &HidApi) -> Vec<DeviceId> {
    api.device_list()
        .filter(|info| DeviceId::is_vendor_channel(info))
        .map(DeviceId::from_info)
        .collect()
}

/// Frames that do not match the current request go to this callback (vendor key events, notices,
/// late replies).
pub type FrameSink = Box<dyn FnMut(&Plaintext) + Send>;

/// An open vendor channel.
pub struct Transport {
    device: hidapi::HidDevice,
    id: DeviceId,
    sink: Option<FrameSink>,
    heartbeats_sent: u64,
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transport")
            .field("id", &self.id)
            .field("heartbeats_sent", &self.heartbeats_sent)
            .finish_non_exhaustive()
    }
}

impl Transport {
    /// Open the first vendor channel found.
    pub fn open_first(api: &HidApi) -> Result<Transport, Error> {
        let id = enumerate(api).into_iter().next().ok_or(Error::NoDevice)?;
        Transport::open(api, &id)
    }

    /// Open a specific interface.
    pub fn open(api: &HidApi, id: &DeviceId) -> Result<Transport, Error> {
        let device = api.open_path(&id.path)?;
        device.set_blocking_mode(false)?;
        Ok(Transport {
            device,
            id: id.clone(),
            sink: None,
            heartbeats_sent: 0,
        })
    }

    /// Interface information.
    pub fn id(&self) -> &DeviceId {
        &self.id
    }

    /// Number of heartbeats sent.
    pub fn heartbeats_sent(&self) -> u64 {
        self.heartbeats_sent
    }

    /// Set the callback that receives unmatched frames.
    pub fn set_sink(&mut self, sink: Option<FrameSink>) {
        self.sink = sink;
    }

    /// Send one request plaintext (at most 64 bytes).
    pub fn send(&mut self, request: &[u8]) -> Result<(), Error> {
        let wire = frame::encode_request(request)?;
        let written = self.device.write(&wire)?;
        if written != wire.len() {
            return Err(Error::Hid(hidapi::HidError::IncompleteSendError {
                sent: written,
                all: wire.len(),
            }));
        }
        Ok(())
    }

    /// Read and decrypt one frame; returns `None` if no data arrives within `timeout`.
    pub fn recv(&mut self, timeout: Duration) -> Result<Option<Plaintext>, Error> {
        let mut buf = [0u8; 64];
        let millis = timeout.as_millis().min(i32::MAX as u128) as i32;
        let n = self.device.read_timeout(&mut buf, millis)?;
        if n == 0 {
            return Ok(None);
        }
        match frame::decode_report(&buf[..n]) {
            Ok(plaintext) => Ok(Some(plaintext)),
            Err(e) => Err(Error::Protocol(e)),
        }
    }

    /// Pass every frame received within `timeout` to the sink; used for monitoring.
    pub fn pump(&mut self, timeout: Duration) -> Result<usize, Error> {
        let deadline = Instant::now() + timeout;
        let mut count = 0;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(count);
            }
            match self.recv(remaining)? {
                Some(plaintext) => {
                    count += 1;
                    if let Some(sink) = self.sink.as_mut() {
                        sink(&plaintext);
                    }
                }
                None => return Ok(count),
            }
        }
    }

    /// Send a request and wait for the first reply that satisfies `is_match`; other frames go to
    /// the sink.
    pub fn transact(
        &mut self,
        request: &[u8],
        timeout: Duration,
        mut is_match: impl FnMut(&Plaintext) -> bool,
    ) -> Result<Plaintext, Error> {
        self.send(request)?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(Error::Timeout);
            }
            match self.recv(remaining)? {
                Some(plaintext) if is_match(&plaintext) => return Ok(plaintext),
                Some(plaintext) => {
                    if let Some(sink) = self.sink.as_mut() {
                        sink(&plaintext);
                    }
                }
                None => return Err(Error::Timeout),
            }
        }
    }

    /// Send one Studio-specific heartbeat. There is no verified acknowledgement for it, so do not
    /// wait for a reply.
    pub fn heartbeat(&mut self) -> Result<(), Error> {
        self.send(&status::HEARTBEAT)?;
        self.heartbeats_sent += 1;
        Ok(())
    }

    /// The host takes control (`true`) or hands it back (`false`). Only sends, does not wait.
    pub fn set_software_online(&mut self, online: bool) -> Result<(), Error> {
        self.send(&status::software_online(online))
    }

    /// Query whether the key unit is online. The receiver always answers; what matters is the
    /// status byte.
    pub fn query_online(&mut self, timeout: Duration) -> Result<bool, Error> {
        let reply = self.transact(&status::ONLINE_REQUEST, timeout, |f| {
            status::is_online_reply(f)
        })?;
        Ok(status::parse_online(&reply)?)
    }

    /// Query the battery. There is no reply when the key unit is off.
    pub fn query_battery(&mut self, timeout: Duration) -> Result<Battery, Error> {
        let reply = self.transact(&status::BATTERY_REQUEST, timeout, |f| {
            status::is_battery_reply(f)
        })?;
        Ok(status::parse_battery(&reply)?)
    }

    /// Read one control's key configuration.
    pub fn read_key(&mut self, index: u8, timeout: Duration) -> Result<KeyConfigReply, Error> {
        let request = keyconfig::read_request(index)?;
        let reply = self.transact(&request, timeout, |f| {
            keyconfig::matches(f, keyconfig::ACCESS_READ_REPLY, index)
        })?;
        Ok(keyconfig::parse_read_reply(&reply)?)
    }

    /// Write one control's key configuration: wait for the write acknowledgement, then verify by
    /// reading back; a mismatch counts as a failure.
    pub fn write_key(
        &mut self,
        index: u8,
        entries: &[KeyEntry],
        timeout: Duration,
    ) -> Result<KeyConfigReply, Error> {
        let request = keyconfig::write_request(index, entries)?;
        self.transact(&request, timeout, |f| keyconfig::is_write_ack(f, index))?;
        let readback = self.read_key(index, timeout)?;
        if readback.entries != entries {
            return Err(Error::ReadbackMismatch {
                expected: entries.to_vec(),
                actual: readback.entries,
            });
        }
        Ok(readback)
    }
}

/// Read-only listener on the receiver's standard HID interface (interface 2), used to notice device
/// activity after control has been handed back.
///
/// Any report (keyboard, mouse, multimedia) means the user touched the device; the content is not
/// parsed and nothing is sent.
pub struct InputWatch {
    device: hidapi::HidDevice,
}

impl fmt::Debug for InputWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InputWatch")
    }
}

impl InputWatch {
    /// Open interface 2 of the same receiver (same serial number) as the given vendor channel.
    pub fn open(api: &HidApi, vendor: &DeviceId) -> Result<InputWatch, Error> {
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == halokey_proto::VENDOR_ID
                    && d.product_id() == halokey_proto::PRODUCT_ID
                    && d.interface_number() == 2
                    && d.serial_number().map(str::to_owned) == vendor.serial
            })
            .ok_or(Error::NoDevice)?;
        let device = api.open_path(info.path())?;
        device.set_blocking_mode(false)?;
        Ok(InputWatch { device })
    }

    /// Whether any input report arrived within `timeout`; reports are read and discarded.
    pub fn saw_activity(&mut self, timeout: Duration) -> Result<bool, Error> {
        let mut buf = [0u8; 64];
        let millis = timeout.as_millis().min(i32::MAX as u128) as i32;
        let n = self.device.read_timeout(&mut buf, millis)?;
        if n == 0 {
            return Ok(false);
        }
        // Drain the remaining reports of the same batch, so that one action does not trigger
        // several resumes.
        while self.device.read_timeout(&mut buf, 0)? > 0 {}
        Ok(true)
    }
}
