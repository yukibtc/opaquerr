#![no_std]
#![warn(missing_docs)]
#![warn(rustdoc::bare_urls)]
#![doc = include_str!("../README.md")]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "alloc")]
use alloc::boxed::Box;
#[cfg(feature = "alloc")]
use alloc::string::ToString;
use core::{error, fmt};

mod macros;

#[doc(hidden)]
#[cfg(feature = "alloc")]
pub mod __private {
    pub use alloc::boxed::Box;
}

#[cfg(feature = "alloc")]
struct Custom<K> {
    kind: K,
    message: Box<str>,
    source: Box<dyn error::Error + Send + Sync>,
}

enum Inner<K> {
    Simple(K),
    Message(K, &'static str),
    #[cfg(feature = "alloc")]
    Custom(Custom<K>),
}

/// An opaque error with a user-defined kind.
///
/// Two errors are equal when they have the same representation and their kinds
/// and messages are equal. Source errors do not participate in equality
/// comparisons.
pub struct Error<K>(Inner<K>);

impl<K> fmt::Debug for Error<K>
where
    K: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Inner::Simple(kind) => f.debug_tuple("Error").field(kind).finish(),
            Inner::Message(kind, message) => {
                f.debug_tuple("Error").field(kind).field(message).finish()
            }
            #[cfg(feature = "alloc")]
            Inner::Custom(e) => f
                .debug_tuple("Error")
                .field(&e.kind)
                .field(&e.source)
                .finish(),
        }
    }
}

impl<K> PartialEq for Error<K>
where
    K: PartialEq,
{
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.kind_ref() == other.kind_ref() && self.message() == other.message()
    }
}

impl<K> Eq for Error<K> where K: Eq {}

impl<K> error::Error for Error<K>
where
    K: fmt::Debug + fmt::Display,
{
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match &self.0 {
            Inner::Simple(_) => None,
            Inner::Message(_, _) => None,
            #[cfg(feature = "alloc")]
            Inner::Custom(e) => Some(&*e.source),
        }
    }
}

impl<K> fmt::Display for Error<K>
where
    K: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Inner::Simple(kind) => kind.fmt(f),
            Inner::Message(_, message) => f.write_str(message),
            #[cfg(feature = "alloc")]
            Inner::Custom(e) => f.write_str(&e.message),
        }
    }
}

impl<K> Error<K> {
    /// Creates a new error from a kind and an arbitrary error payload.
    ///
    /// The payload is preserved as the error source, and its display output is
    /// captured as the error message.
    #[inline]
    #[cfg(feature = "alloc")]
    pub fn new<E>(kind: K, error: E) -> Self
    where
        E: Into<Box<dyn error::Error + Send + Sync>>,
    {
        let source: Box<dyn error::Error + Send + Sync> = error.into();
        let message: Box<str> = source.to_string().into_boxed_str();

        Self(Inner::Custom(Custom {
            kind,
            message,
            source,
        }))
    }

    /// Creates an error without a specific message or source.
    #[inline]
    pub const fn simple(kind: K) -> Self {
        Self(Inner::Simple(kind))
    }

    /// Creates an error with a static message.
    #[inline]
    pub const fn with_static_message(kind: K, message: &'static str) -> Self {
        Self(Inner::Message(kind, message))
    }

    const fn kind_ref(&self) -> &K {
        match &self.0 {
            Inner::Simple(k) => k,
            Inner::Message(k, ..) => k,
            #[cfg(feature = "alloc")]
            Inner::Custom(c) => &c.kind,
        }
    }

    fn message(&self) -> Option<&str> {
        match &self.0 {
            Inner::Simple(_) => None,
            Inner::Message(_, msg) => Some(msg),
            #[cfg(feature = "alloc")]
            Inner::Custom(c) => Some(c.message.as_ref()),
        }
    }
}

impl<K> Error<K>
where
    K: Copy,
{
    /// Returns the error kind.
    #[inline]
    pub const fn kind(&self) -> K {
        *self.kind_ref()
    }
}

impl<K> From<K> for Error<K> {
    #[inline]
    fn from(kind: K) -> Self {
        Self(Inner::Simple(kind))
    }
}

impl<K> From<(K, &'static str)> for Error<K> {
    #[inline]
    fn from((kind, message): (K, &'static str)) -> Self {
        Self::with_static_message(kind, message)
    }
}

#[cfg(feature = "alloc")]
impl<K> From<(K, Box<dyn error::Error + Send + Sync>)> for Error<K> {
    #[inline]
    fn from((kind, error): (K, Box<dyn error::Error + Send + Sync>)) -> Self {
        Self::new(kind, error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    define_kind! {
        exhaustive
        pub ErrorKind {
            Invalid => "input is invalid",
            Other => "other error",
        }
    }

    #[test]
    fn test_eq() {
        // Same variants compare equal.
        assert_eq!(
            Error::simple(ErrorKind::Invalid),
            Error::simple(ErrorKind::Invalid)
        );
        assert_ne!(
            Error::simple(ErrorKind::Invalid),
            Error::simple(ErrorKind::Other)
        );

        // Static messages compare by kind and message.
        let message = Error::with_static_message(ErrorKind::Invalid, "message");
        assert_eq!(
            message,
            Error::with_static_message(ErrorKind::Invalid, "message")
        );
        assert_ne!(
            message,
            Error::with_static_message(ErrorKind::Invalid, "other")
        );

        // A static message equals a custom error with the same kind and
        // message, regardless of representation.
        #[cfg(feature = "alloc")]
        let custom = Error::new(ErrorKind::Invalid, "message");
        #[cfg(feature = "alloc")]
        assert_eq!(message, custom);

        // Kind still participates.
        #[cfg(feature = "alloc")]
        assert_ne!(message, Error::new(ErrorKind::Other, "message"));

        // Message still participates.
        #[cfg(feature = "alloc")]
        assert_ne!(message, Error::new(ErrorKind::Invalid, "other"));

        // A simple error has no message, so it differs from any error with a message.
        assert_ne!(Error::simple(ErrorKind::Invalid), message);
        #[cfg(feature = "alloc")]
        assert_ne!(Error::simple(ErrorKind::Invalid), custom);
    }
}
