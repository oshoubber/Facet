//! The two default resources in gltf 1.4.1 require only private lazy statics.
#[macro_export]
macro_rules! lazy_static {
    (static ref $name:ident : $ty:ty = $init:expr;) => {
        static $name: ::std::sync::LazyLock<$ty> = ::std::sync::LazyLock::new(|| $init);
    };
}
