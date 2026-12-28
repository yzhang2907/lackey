//! The `tr!` macro, used through `lackey_i18n::tr!`.

use std::collections::HashMap;
use std::sync::OnceLock;

use proc_macro::TokenStream;
use quote::quote;
use syn::LitStr;
use syn::parse::{Parse, ParseStream};

type Table = HashMap<String, String>;

/// A locale file as a map from the English text to its translation.
fn load(file: &str) -> Result<Table, String> {
    let path = format!("{}/../../locales/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path} is not valid: {e}"))
}

/// The English format string, and the arguments after it as they were written.
struct Message {
    english: LitStr,
    args: proc_macro2::TokenStream,
}

impl Parse for Message {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Message {
            english: input.parse()?,
            args: input.parse()?,
        })
    }
}

/// The translation as a literal with the span of the English one, so that variables captured
/// inline resolve at the call and errors point there.
fn translated(
    table: &Result<Table, String>,
    file: &str,
    english: &LitStr,
) -> Result<LitStr, syn::Error> {
    let fail = |message: String| syn::Error::new(english.span(), message);
    let table = table.as_ref().map_err(|e| fail(e.clone()))?;
    let text = table
        .get(&english.value())
        .ok_or_else(|| fail(format!("no translation of this text in locales/{file}")))?;
    Ok(LitStr::new(text, english.span()))
}

/// See `lackey_i18n::tr!`.
#[proc_macro]
pub fn tr(input: TokenStream) -> TokenStream {
    static ZH: OnceLock<Result<Table, String>> = OnceLock::new();
    static JA: OnceLock<Result<Table, String>> = OnceLock::new();

    let Message { english, args } = syn::parse_macro_input!(input as Message);
    let zh = translated(ZH.get_or_init(|| load("zh.json")), "zh.json", &english);
    let ja = translated(JA.get_or_init(|| load("ja.json")), "ja.json", &english);
    let (zh, ja) = match (zh, ja) {
        (Ok(zh), Ok(ja)) => (zh, ja),
        (Err(e), _) | (_, Err(e)) => return e.to_compile_error().into(),
    };
    quote! {
        match ::lackey_i18n::current() {
            ::lackey_i18n::Lang::En => ::std::format!(#english #args),
            ::lackey_i18n::Lang::Zh => ::std::format!(#zh #args),
            ::lackey_i18n::Lang::Ja => ::std::format!(#ja #args),
        }
    }
    .into()
}
