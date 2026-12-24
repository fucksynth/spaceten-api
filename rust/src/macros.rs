//! Macros that keep the models short.

/// An enum with fixed string values that also keeps the ones it doesn't know.
macro_rules! open_enum {
    ($($(#[$m:meta])* pub enum $name:ident { $($(#[$vm:meta])* $v:ident = $s:literal),* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $($(#[$vm])* $v,)*
            /// A value this version of the crate doesn't know, exactly as the server sent it.
            Other(String),
        }

        impl $name {
            /// The value as it travels over the wire.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$v => $s,)*
                    Self::Other(s) => s,
                }
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                match s {
                    $($s => Self::$v,)*
                    _ => Self::Other(s.to_owned()),
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::Other(String::new())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                // anything that isn't a string is kept too, as its json text
                Ok(match serde_json::Value::deserialize(d)? {
                    serde_json::Value::String(s) => Self::from(s.as_str()),
                    v => Self::Other(v.to_string()),
                })
            }
        }
    )*};
}

/// A struct the server sends. Fields in the round brackets must be there, everything else has a default.
macro_rules! model {
    ($($(#[$m:meta])* pub struct $name:ident $(($($rf:ident : $rt:ty = $doc:literal),+))? {
        $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)?
    })*) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
        #[non_exhaustive]
        pub struct $name {
            $($(#[doc = $doc] pub $rf: $rt,)+)?
            $($(#[$fm])* #[serde(default)] pub $f: $t,)*
        }
    )*};
}

pub(crate) use {model, open_enum};
