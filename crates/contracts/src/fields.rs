use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
type Fields = std::collections::BTreeMap<String, String>;

/// Reject duplicate keys before a map can silently overwrite their values.
pub struct DistinctFields<const N: usize>(pub Fields);
pub type CommandFields = DistinctFields<40>;
pub(crate) fn decode<'de, D: Deserializer<'de>>(d: D) -> Result<Fields, D::Error> {
    Ok(CommandFields::deserialize(d)?.0)
}

impl<'de, const N: usize> Deserialize<'de> for DistinctFields<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StrictFields<const MAX: usize>;
        impl<'de, const MAX: usize> Visitor<'de> for StrictFields<MAX> {
            type Value = DistinctFields<MAX>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object with distinct string fields")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut fields = Fields::new();
                while let Some((key, value)) = map.next_entry::<String, String>()? {
                    if fields.len() >= MAX || fields.insert(key, value).is_some() {
                        return Err(A::Error::custom("duplicate or excessive command fields"));
                    }
                }
                Ok(DistinctFields(fields))
            }
        }
        deserializer.deserialize_map(StrictFields::<N>)
    }
}
