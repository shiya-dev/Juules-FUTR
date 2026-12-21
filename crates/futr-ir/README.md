# futr-ir

Rust implementation of FUTR's original schema-1 rendering IR. It preserves the
legacy Java JSON field names and operation names so captured scenes can migrate
without silently changing their wire representation.

This crate is backend-neutral. It validates scenes and provides JSON
encode/decode; rendering is handled by other crates.
