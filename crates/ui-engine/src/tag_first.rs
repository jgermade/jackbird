//! The interfaces' tagged objects (`{"type": "addRoot", "label": "Music"}`) read without buffering
//! them. serde's own internally tagged enums (`#[serde(tag = "type")]`) cannot know where the tag
//! is, so they copy each object into a buffer first and read every variant again from it: in the
//! wasm build that was more than a quarter of the module (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! "the type-first reader"). The interfaces always write `type` first, so these read it first and
//! then the variant's fields from the same object, as they come.
//!
//! An enum opts in with `#[serde(remote = "Self")]` (its derives become inherent functions, read
//! and written as externally tagged) and [`tag_first!`](crate::tag_first), which implements
//! `Serialize` and `Deserialize` around them. What it writes is what `tag = "type"` wrote. An
//! object whose first key is not `type` is refused: whoever builds the JSON from a map that sorts
//! its keys (a `serde_json::Value`) passes its text instead.

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, DeserializeSeed, Deserializer, EnumAccess, IgnoredAny, MapAccess, VariantAccess, Visitor};
use serde::ser::{self, Impossible, Serialize, SerializeMap, SerializeStruct, SerializeStructVariant, Serializer};
use std::fmt;

/// The key that names the variant.
const TAG: &str = "type";

/// `Serialize` and `Deserialize` for enums derived with `#[serde(remote = "Self")]`, type first.
macro_rules! tag_first {
    ($($kind:ty),* $(,)?) => {$(
        impl serde::Serialize for $kind {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                <$kind>::serialize(self, $crate::tag_first::Writer(serializer))
            }
        }
        impl<'de> serde::Deserialize<'de> for $kind {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <$kind>::deserialize($crate::tag_first::Reader(deserializer))
            }
        }
    )*};
}
pub(crate) use tag_first;

/// A deserializer that reads an enum as an object with its `type` first.
pub struct Reader<D>(pub D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Reader<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_any(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.0.deserialize_map(Tagged { name, visitor })
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// The object: its first key must be `type`.
struct Tagged<V> {
    name: &'static str,
    visitor: V,
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Tagged<V> {
    type Value = V::Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "an object of {}, its \"{TAG}\" first", self.name)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<V::Value, A::Error> {
        if map.next_key_seed(IsTag)? != Some(true) {
            return Err(de::Error::custom(format_args!(
                "an object of {} has its \"{TAG}\" first",
                self.name
            )));
        }
        self.visitor.visit_enum(Variant(map))
    }
}

/// Whether a key is `type`.
struct IsTag;

impl<'de> DeserializeSeed<'de> for IsTag {
    type Value = bool;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<bool, D::Error> {
        deserializer.deserialize_identifier(self)
    }
}

impl Visitor<'_> for IsTag {
    type Value = bool;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a key")
    }

    fn visit_str<E: de::Error>(self, key: &str) -> Result<bool, E> {
        Ok(key == TAG)
    }
}

/// The variant `type` names, and its fields: the rest of the object.
struct Variant<A>(A);

impl<'de, A: MapAccess<'de>> EnumAccess<'de> for Variant<A> {
    type Error = A::Error;
    type Variant = Self;

    fn variant_seed<S: DeserializeSeed<'de>>(mut self, seed: S) -> Result<(S::Value, Self), A::Error> {
        let variant = self.0.next_value_seed(seed)?;
        Ok((variant, self))
    }
}

impl<'de, A: MapAccess<'de>> VariantAccess<'de> for Variant<A> {
    type Error = A::Error;

    fn unit_variant(mut self) -> Result<(), A::Error> {
        while self.0.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<S::Value, A::Error> {
        seed.deserialize(MapAccessDeserializer::new(self.0))
    }

    fn tuple_variant<V: Visitor<'de>>(self, _len: usize, _visitor: V) -> Result<V::Value, A::Error> {
        Err(de::Error::custom("a tagged variant holds fields, not a tuple"))
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, A::Error> {
        visitor.visit_map(self.0)
    }
}

/// What only an enum's variant is written as.
fn refused<E: ser::Error>() -> E {
    E::custom("a tagged enum writes its variants as objects")
}

/// The serializer methods a tagged variant never calls.
macro_rules! refuse {
    ($($method:ident($($argument:ty),*) -> $answer:ty;)*) => {$(
        fn $method(self, $(_: $argument),*) -> Result<$answer, Self::Error> {
            Err(refused())
        }
    )*};
}

/// The methods every serializer here refuses: everything but objects and variants.
macro_rules! refuse_values {
    () => {
        refuse! {
            serialize_bool(bool) -> S::Ok;
            serialize_i8(i8) -> S::Ok;
            serialize_i16(i16) -> S::Ok;
            serialize_i32(i32) -> S::Ok;
            serialize_i64(i64) -> S::Ok;
            serialize_u8(u8) -> S::Ok;
            serialize_u16(u16) -> S::Ok;
            serialize_u32(u32) -> S::Ok;
            serialize_u64(u64) -> S::Ok;
            serialize_f32(f32) -> S::Ok;
            serialize_f64(f64) -> S::Ok;
            serialize_char(char) -> S::Ok;
            serialize_str(&str) -> S::Ok;
            serialize_bytes(&[u8]) -> S::Ok;
            serialize_none() -> S::Ok;
            serialize_unit() -> S::Ok;
            serialize_unit_struct(&'static str) -> S::Ok;
            serialize_seq(Option<usize>) -> Self::SerializeSeq;
            serialize_tuple(usize) -> Self::SerializeTuple;
            serialize_tuple_struct(&'static str, usize) -> Self::SerializeTupleStruct;
            serialize_tuple_variant(&'static str, u32, &'static str, usize) -> Self::SerializeTupleVariant;
        }

        fn serialize_some<T: Serialize + ?Sized>(self, _: &T) -> Result<S::Ok, S::Error> {
            Err(refused())
        }

        fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, _: &T) -> Result<S::Ok, S::Error> {
            Err(refused())
        }
    };
}

/// A serializer that writes an enum's variant as an object with its `type` first.
pub struct Writer<S>(pub S);

impl<S: Serializer> Serializer for Writer<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = Impossible<S::Ok, S::Error>;
    type SerializeTuple = Impossible<S::Ok, S::Error>;
    type SerializeTupleStruct = Impossible<S::Ok, S::Error>;
    type SerializeTupleVariant = Impossible<S::Ok, S::Error>;
    type SerializeMap = Impossible<S::Ok, S::Error>;
    type SerializeStruct = Impossible<S::Ok, S::Error>;
    type SerializeStructVariant = Fields<S::SerializeStruct>;

    refuse_values!();

    refuse! {
        serialize_map(Option<usize>) -> Self::SerializeMap;
        serialize_struct(&'static str, usize) -> Self::SerializeStruct;
    }

    fn serialize_unit_variant(self, name: &'static str, _: u32, variant: &'static str) -> Result<S::Ok, S::Error> {
        let mut object = self.0.serialize_struct(name, 1)?;
        object.serialize_field(TAG, variant)?;
        object.end()
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(Within {
            serializer: self.0,
            variant,
        })
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Fields<S::SerializeStruct>, S::Error> {
        let mut object = self.0.serialize_struct(name, len + 1)?;
        object.serialize_field(TAG, variant)?;
        Ok(Fields(object))
    }
}

/// A struct variant's fields, after its `type`.
pub struct Fields<O>(O);

impl<O: SerializeStruct> SerializeStructVariant for Fields<O> {
    type Ok = O::Ok;
    type Error = O::Error;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, value: &T) -> Result<(), O::Error> {
        self.0.serialize_field(key, value)
    }

    fn skip_field(&mut self, key: &'static str) -> Result<(), O::Error> {
        self.0.skip_field(key)
    }

    fn end(self) -> Result<O::Ok, O::Error> {
        self.0.end()
    }
}

/// A newtype variant's value: an object, written with the variant's `type` first.
struct Within<S> {
    serializer: S,
    variant: &'static str,
}

impl<S: Serializer> Serializer for Within<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = Impossible<S::Ok, S::Error>;
    type SerializeTuple = Impossible<S::Ok, S::Error>;
    type SerializeTupleStruct = Impossible<S::Ok, S::Error>;
    type SerializeTupleVariant = Impossible<S::Ok, S::Error>;
    type SerializeMap = S::SerializeMap;
    type SerializeStruct = S::SerializeStruct;
    type SerializeStructVariant = Impossible<S::Ok, S::Error>;

    refuse_values!();

    refuse! {
        serialize_unit_variant(&'static str, u32, &'static str) -> S::Ok;
        serialize_struct_variant(&'static str, u32, &'static str, usize) -> Self::SerializeStructVariant;
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<S::Ok, S::Error> {
        Err(refused())
    }

    fn serialize_map(self, len: Option<usize>) -> Result<S::SerializeMap, S::Error> {
        let mut object = self.serializer.serialize_map(len.map(|len| len + 1))?;
        object.serialize_entry(TAG, self.variant)?;
        Ok(object)
    }

    fn serialize_struct(self, name: &'static str, len: usize) -> Result<S::SerializeStruct, S::Error> {
        let mut object = self.serializer.serialize_struct(name, len + 1)?;
        object.serialize_field(TAG, self.variant)?;
        Ok(object)
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    #[derive(Serialize, Deserialize, Debug, PartialEq, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Inner {
        some_word: String,
    }

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    #[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
    enum Kind {
        Plain,
        Fields {
            the_count: u32,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            maybe: Option<String>,
        },
        Held(Inner),
        Nested {
            kind: Box<Kind>,
        },
    }
    tag_first!(Kind);

    /// What serde's own `tag = "type"` writes and reads, for comparison.
    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    #[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
    enum Derived {
        Plain,
        Fields {
            the_count: u32,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            maybe: Option<String>,
        },
        Held(Inner),
    }

    #[test]
    fn it_writes_what_serde_tagging_writes() {
        let pairs = [
            (Kind::Plain, Derived::Plain),
            (
                Kind::Fields {
                    the_count: 3,
                    maybe: None,
                },
                Derived::Fields {
                    the_count: 3,
                    maybe: None,
                },
            ),
            (
                Kind::Fields {
                    the_count: 3,
                    maybe: Some("x".into()),
                },
                Derived::Fields {
                    the_count: 3,
                    maybe: Some("x".into()),
                },
            ),
            (
                Kind::Held(Inner { some_word: "w".into() }),
                Derived::Held(Inner { some_word: "w".into() }),
            ),
        ];
        for (kind, derived) in pairs {
            let text = serde_json::to_string(&kind).unwrap();
            assert_eq!(text, serde_json::to_string(&derived).unwrap());
            assert_eq!(serde_json::from_str::<Kind>(&text).unwrap(), kind);
        }
        assert_eq!(serde_json::to_string(&Kind::Plain).unwrap(), r#"{"type":"plain"}"#);
    }

    #[test]
    fn it_reads_type_first_and_fields_as_they_come() {
        let read = |text: &str| serde_json::from_str::<Kind>(text);
        assert_eq!(
            read(r#"{"type":"fields","maybe":"m","theCount":2,"unknown":[1,{"a":2}]}"#).unwrap(),
            Kind::Fields {
                the_count: 2,
                maybe: Some("m".into())
            }
        );
        assert_eq!(read(r#"{"type":"plain","extra":{"x":1}}"#).unwrap(), Kind::Plain);
        assert_eq!(read(r#"{"type":"held"}"#).unwrap(), Kind::Held(Inner::default()));
        assert_eq!(
            read(r#"{"type":"nested","kind":{"type":"held","someWord":"s"}}"#).unwrap(),
            Kind::Nested {
                kind: Box::new(Kind::Held(Inner { some_word: "s".into() }))
            }
        );
    }

    #[test]
    fn it_refuses_what_is_not_type_first() {
        let read = |text: &str| serde_json::from_str::<Kind>(text).unwrap_err().to_string();
        assert!(read(r#"{"theCount":2,"type":"fields"}"#).contains(r#"has its "type" first"#));
        assert!(read(r#"{}"#).contains(r#"has its "type" first"#));
        assert!(read(r#"{"type":"nothing"}"#).contains("unknown variant `nothing`"));
        assert!(read(r#"{"type":"fields"}"#).contains("missing field `theCount`"));
        assert!(read(r#""plain""#).contains("invalid type"));
        // A map that sorts its keys puts `type` after `theCount`: such JSON is passed as text.
        let sorted = json!({ "type": "fields", "theCount": 2 });
        assert!(serde_json::from_value::<Kind>(sorted).is_err());
    }
}
