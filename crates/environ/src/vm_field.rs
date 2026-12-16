//! Names for the fields of the `#[checked]` `VM*` types, which libcalls use to
//! declare the fields they may read and write.
//!
//! Each `#[checked]` type `VMFoo` gets an enum `vm_field::VMFoo` with one
//! variant per field, and [`VmField`] has a `VMFoo` variant wrapping it. A
//! struct's `#[aggregate]` fields have no variant: their interiors are named
//! through their own types. An `#[indexed]` field has a single variant covering
//! every element. An enum type has just `tag` and `payload` variants, matching
//! its alias regions.

/// Generate `VmField` and the per-type field enums for the `#[checked]` types.
#[allow(
    unused_macro_rules,
    reason = "the struct and enum arms are each unused while no type of that kind is checked"
)]
macro_rules! define_vm_fields {
    (@munch [ $( $Name:ident )* ]) => {
        /// A field of one of the `#[checked]` `VM*` types defined by
        /// `for_each_vm_type!`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum VmField {
            $(
                #[doc = concat!("A field of `", stringify!($Name), "`.")]
                $Name($Name),
            )*
        }
    };

    (@munch [ $( $done:ident )* ]
        $(#[doc = $sdoc:literal])*
        $(#[cfg($($scfg:tt)*)])?
        $(#[derive($($d:ident),*)])?
        #[repr($($repr:tt)*)]
        #[snake_name = $snake:ident]
        #[checked]
        $svis:vis struct $Name:ident { $($body:tt)* }
        $($rest:tt)*
    ) => {
        define_vm_fields!(@fields $Name [] $($body)*);
        define_vm_fields!(@munch [ $($done)* $Name ] $($rest)*);
    };

    (@munch [ $( $done:ident )* ]
        $(#[doc = $sdoc:literal])*
        $(#[cfg($($scfg:tt)*)])?
        $(#[derive($($d:ident),*)])?
        #[repr($($repr:tt)*)]
        #[snake_name = $snake:ident]
        #[checked]
        $svis:vis enum $Name:ident { $($body:tt)* }
        $($rest:tt)*
    ) => {
        #[doc = concat!("The fields of `", stringify!($Name), "`.")]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[allow(non_camel_case_types, reason = "named after the enum's alias regions")]
        pub enum $Name {
            /// The enum's tag.
            tag,
            /// All of the enum's variants' fields, which overlap in memory.
            payload,
        }

        define_vm_fields!(@munch [ $($done)* $Name ] $($rest)*);
    };

    (@munch [ $( $done:ident )* ]
        $(#[doc = $sdoc:literal])*
        $(#[cfg($($scfg:tt)*)])?
        $(#[derive($($d:ident),*)])?
        #[repr($($repr:tt)*)]
        #[snake_name = $snake:ident]
        $svis:vis $kind:ident $Name:ident { $($body:tt)* }
        $($rest:tt)*
    ) => {
        define_vm_fields!(@munch [ $($done)* ] $($rest)*);
    };

    (@fields $Name:ident [ $( $fname:ident )* ]) => {
        #[doc = concat!("The fields of `", stringify!($Name), "`.")]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[allow(non_camel_case_types, reason = "named after the struct's fields")]
        pub enum $Name {
            $(
                #[doc = concat!("`", stringify!($Name), "::", stringify!($fname), "`.")]
                $fname,
            )*
        }
    };
    (@fields $Name:ident [ $( $done:ident )* ]
        $(#[doc = $fdoc:literal])* #[aggregate] $fvis:vis $fname:ident : $fty:ty ,
        $($rest:tt)*
    ) => {
        define_vm_fields!(@fields $Name [ $($done)* ] $($rest)*);
    };
    (@fields $Name:ident [ $( $done:ident )* ]
        $(#[$fattr:meta])* $fvis:vis $fname:ident : $fty:ty ,
        $($rest:tt)*
    ) => {
        define_vm_fields!(@fields $Name [ $($done)* $fname ] $($rest)*);
    };

    ( $($defs:tt)* ) => {
        define_vm_fields!(@munch [] $($defs)*);
    };
}
crate::for_each_vm_type!(define_vm_fields);

/// The fields of the `#[checked]` `VM*` types that a libcall may read and
/// write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibcallEffects {
    /// The fields the libcall may read, or `None` if it may read anything.
    pub reads: Option<&'static [VmField]>,

    /// The fields the libcall may write, or `None` if it may write anything.
    pub writes: Option<&'static [VmField]>,
}

impl LibcallEffects {
    /// The effects of a libcall that may read and write anything.
    pub const ALL: Self = Self {
        reads: None,
        writes: None,
    };

    /// May the libcall read `field`?
    pub fn may_read(&self, field: VmField) -> bool {
        self.reads.is_none_or(|fields| fields.contains(&field))
    }

    /// May the libcall write `field`?
    pub fn may_write(&self, field: VmField) -> bool {
        self.writes.is_none_or(|fields| fields.contains(&field))
    }

    /// May the libcall read and write anything?
    pub fn is_all(&self) -> bool {
        self.reads.is_none() && self.writes.is_none()
    }
}
