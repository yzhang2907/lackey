use core::fmt;

use halokey_i18n::tr;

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
                "设备报文格式无效",
                "Invalid device frame",
                "デバイスのフレーム形式が不正です"
            ),
            Error::RequestTooLong => tr!(
                "请求超过 64 字节明文上限",
                "Request exceeds the 64-byte plaintext limit",
                "リクエストが平文 64 バイトの上限を超えています"
            ),
            Error::InvalidEntries => tr!(
                "按键配置条目不完整或格式无效",
                "Key table entries are incomplete or invalid",
                "キー設定のエントリが不完全か不正です"
            ),
            Error::InvalidControl => tr!(
                "控件编号超出可写范围",
                "Control index is outside the writable range",
                "コントロール番号が書き込み可能な範囲外です"
            ),
            Error::UnsupportedKey => tr!(
                "此键码尚未确认可用",
                "This keycode has not been confirmed to work",
                "このキーコードは動作確認されていません"
            ),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for Error {}
