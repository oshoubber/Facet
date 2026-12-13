//! The subset of integer collections used by egui and epaint.
//! Use the standard hash builder and preserve egui's marker implementations.
pub trait IsEnabled {}
pub type IntMap<K, V> = std::collections::HashMap<K, V>;
pub type IntSet<K> = std::collections::HashSet<K>;
