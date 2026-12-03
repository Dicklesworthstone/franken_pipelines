macro_rules! classify_output_fields {
    ($name:ident, $class:ident, { $($field:ident: $field_class:ident),+ $(,)? }) => {
        const _: () = {
            // Type-check a complete initializer without creating a value.
            let _ = |$($field),+| $name { $($field),+ };
        };
        impl ClassifiedOutput for $name {
            const OUTPUT_CLASS: OutputClass = OutputClass::$class;
            const FIELD_CLASSES: &'static [(&'static str, OutputClass)] = &[
                $((stringify!($field), OutputClass::$field_class),)+
            ];
        }
    };
    ($name:ident, $class:ident, [
        $($variant:ident
            $({ $($field:ident: $field_class:ident),+ $(,)? })?
            $(( $($item:ident: $item_class:ident),+ $(,)? ))?
        ),+ $(,)?
    ]) => {
        const _: fn(&$name) = |value| match value {
            $($name::$variant
                $({ $($field: _,)+ })?
                $(( $(classify_output_fields!(@ignore $item),)+ ))?
                => {},)+
        };
        impl ClassifiedOutput for $name {
            const OUTPUT_CLASS: OutputClass = OutputClass::$class;
            const FIELD_CLASSES: &'static [(&'static str, OutputClass)] = &[
                $(
                    $($((concat!(stringify!($variant), ".", stringify!($field)), OutputClass::$field_class),)+)?
                    $($((concat!(stringify!($variant), ".", stringify!($item)), OutputClass::$item_class),)+)?
                )+
            ];
        }
    };
    (@ignore $item:ident) => { _ };
}
pub(crate) use classify_output_fields;
