//! Calendar days as the usage endpoints take them: `YYYY-MM-DD`, UTC.

/// Today plus `offset_days` (negative for the past), as a `YYYY-MM-DD` UTC
/// date. The ledger's `to` is exclusive, so "through today" is `utc_day(1)`.
#[cfg(target_arch = "wasm32")]
pub fn utc_day(offset_days: i64) -> String {
    let ms = js_sys::Date::now() + (offset_days as f64) * 86_400_000.0;
    let iso: String = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms))
        .to_iso_string()
        .into();
    iso[..10].to_string()
}
