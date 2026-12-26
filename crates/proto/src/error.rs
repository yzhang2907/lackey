use core::fmt;

use lackey_i18n::tr;

/// Protocol-layer errors. They only describe facts of the "invalid frame" kind and do not include
/// transport errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The report length or report ID does not match the vendor-channel format.
    InvalidFrame,
    /// The request exceeds the 64-byte plaintext limit.
    RequestTooLong,
    /// The number or layout of entries in the key configuration is invalid.
    InvalidEntries,
    /// The control number is outside the writable range.
    InvalidControl,
    /// The keycode is outside the range confirmed to work.
    UnsupportedKey,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::InvalidFrame => tr!(
                "Lackey 读不懂设备发来的数据",
                "The device sent something Lackey does not understand",
                "デバイスから不明なデータを受信しました"
            ),
            Error::RequestTooLong => tr!(
                "要发送的内容太长，超过了 64 字节",
                "Lackey tried to send more than the 64 bytes the device accepts",
                "送信データが 64 バイトの上限を超えています"
            ),
            Error::InvalidEntries => tr!(
                "按键设置不完整或格式不对",
                "The list of keys is incomplete or not valid",
                "キーの設定データが不完全か、正しくありません"
            ),
            Error::InvalidControl => tr!(
                "控件编号超出范围",
                "The device has no control with this number",
                "コントロール番号が書き込める範囲を超えています"
            ),
            Error::UnsupportedKey => tr!(
                "暂不支持这个键码",
                "This key is not known to work on the device",
                "このキーコードは動作が確認されていません"
            ),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for Error {}
