//! Reject ambiguous data before it can become a decision or a review verdict.

use {
    super::{LIMIT, Plan},
    crate::config::Names,
    anyhow::{Context, Result, ensure},
    serde::de::{DeserializeOwned, Deserializer, Error, MapAccess, SeqAccess, Visitor},
    serde_json::value::RawValue,
    std::{fmt, io::Read},
};

pub(super) fn plan(raw: &str) -> Result<Plan> {
    fn check(value: &toml::Value) -> bool {
        match value {
            toml::Value::Table(t) => t.iter().all(|(k, v)| allowed(k) && check(v)),
            toml::Value::Array(a) => a.iter().all(check),
            // TOML floats may round or convert to null before JSON sees them.
            toml::Value::Float(_) | toml::Value::Datetime(_) => false,
            _ => true,
        }
    }
    let invalid = |e: toml::de::Error| anyhow::anyhow!("invalid plan: {}", e.message());
    let data: toml::Value = toml::from_str(raw).map_err(invalid)?;
    ensure!(
        data.get("version").and_then(toml::Value::as_integer) != Some(1)
            || data.get("checks").is_none(),
        "checks require flow version 2"
    );
    ensure!(
        check(&data),
        "use integers or quoted decimals, quote dates and avoid reserved JSON keys"
    );
    let plan: Plan = data.try_into().map_err(invalid)?;
    crate::rules::files::scan(&serde_json::to_string(&plan)?)?;
    Ok(plan)
}

pub(super) fn read_json<T: DeserializeOwned>(input: impl Read) -> Result<T> {
    let mut buf = Vec::new();
    input.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() as u64 <= LIMIT, "JSON input exceeds 128 KiB");
    let raw: &RawValue = serde_json::from_slice(&buf).context("invalid flow JSON")?;
    Fields(64).check(raw)?;
    let decoded: serde_json::Value = serde_json::from_str(raw.get())?;
    crate::rules::files::scan(&serde_json::to_string(&decoded)?)?;
    serde_json::from_str(raw.get()).context("invalid flow JSON")
}

fn allowed(key: &str) -> bool {
    !key.starts_with("$serde_json::private::")
}

// Check object keys before collecting them in a map, including nested
// objects and escaped spellings of the same key. Leave numbers untouched.
struct Fields(u8);

impl Fields {
    fn check(self, raw: &RawValue) -> serde_json::Result<()> {
        let mut decoder = serde_json::Deserializer::from_str(raw.get());
        match raw.get().as_bytes().first() {
            Some(b'{' | b'[') if self.0 == 0 => Err(Error::custom("JSON nesting exceeds 64")),
            Some(b'{') => decoder.deserialize_map(self),
            Some(b'[') => decoder.deserialize_seq(self),
            _ => Ok(()),
        }
    }
}

impl<'de> Visitor<'de> for Fields {
    type Value = ();

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("JSON with unique fields")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut names = Names::new();
        while let Some(key) = map.next_key::<String>()? {
            if !allowed(&key) || !names.insert(key) {
                return Err(Error::custom("duplicate or reserved JSON field"));
            }
            Fields(self.0 - 1)
                .check(map.next_value()?)
                .map_err(Error::custom)?;
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while let Some(item) = seq.next_element()? {
            Fields(self.0 - 1).check(item).map_err(Error::custom)?;
        }
        Ok(())
    }
}
