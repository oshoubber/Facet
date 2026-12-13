//! Accept the conditional syntax used by the current Windows dependency graph.
#![no_std]
#[macro_export]
macro_rules! cfg_if {
    (if #[cfg($first:meta)] { $($yes:tt)* }
     $(else if #[cfg($next:meta)] { $($more:tt)* })*
     $(else { $($last:tt)* })?) => {
        ::core::cfg_select! {
            $first => { $($yes)* }
            $( $next => { $($more)* } )*
            _ => { $($($last)*)? }
        }
    };
}
