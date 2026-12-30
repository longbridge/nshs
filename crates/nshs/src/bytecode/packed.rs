//! The code of functions as packages keep it.
//!
//! A program that starts reads some thousand instructions it has not run
//! before, once each. Read field by field they took longer than to run them. So
//! they are kept nearly as they are in memory: as four halves of words, of
//! which each is one byte where the other is zero, as in most.

use std::mem::MaybeUninit;

use serde::{
    de,
    ser::{self, Impossible},
    Deserialize, Deserializer, Serialize, Serializer,
};

use crate::{bytecode::Op, mir::items::Items};

const SIZE: usize = size_of::<Op>();

/// `#[serde(with = "packed")]` of a function's code.
pub fn serialize<S: Serializer>(code: &Items<Op>, s: S) -> Result<S::Ok, S::Error> {
    // For every two instructions a byte, with a bit for each half that takes
    // two bytes; then the bytes of all.
    let mut long = vec![0u8; code.len().div_ceil(2)];
    let mut bytes = Vec::with_capacity(code.len() * 5);
    for (i, op) in code.iter().enumerate() {
        for (k, half) in op_bytes(op).as_chunks::<2>().0.iter().enumerate() {
            bytes.push(half[0]);
            if half[1] != 0 {
                bytes.push(half[1]);
                long[i / 2] |= 1 << (i % 2 * 4 + k);
            }
        }
    }
    long.append(&mut bytes);
    (code.len() as u32, Bytes(&long)).serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Items<Op>, D::Error> {
    let (n, bytes) = <(u32, Read<'de>)>::deserialize(d)?;
    let n = n as usize;
    let fail = || de::Error::custom("code ends early");
    let (long, bytes) = bytes.0.split_at_checked(n.div_ceil(2)).ok_or_else(fail)?;
    if bytes.len() < n * (SIZE / 2) {
        return Err(fail());
    }
    let mut at = 0;
    let code = Items::fill(n, |i| {
        // (Of what is not there, which only damaged code reads, zero.)
        let mut word = match bytes.get(at..at + SIZE) {
            Some(next) => u64::from_le_bytes(next.try_into().expect("8 bytes")),
            None => (bytes.get(at..).unwrap_or_default().iter())
                .rev()
                .fold(0, |word, b| word << 8 | *b as u64),
        };
        let long = long[i / 2] >> (i % 2 * 4);
        let mut op = 0u64;
        for k in 0..SIZE / 2 {
            // (Without branches: 0xff or 0xffff, 8 or 16.)
            let two = (long >> k & 1) as u64;
            op |= (word & (0xff | (two * 0xff) << 8)) << (16 * k);
            word >>= 8 << two;
            at += 1 + two as usize;
        }
        // SAFETY: these are the bytes of an instruction that `op_bytes` gave:
        // code is read by the build that wrote it (`SCHEMA_HASH`).
        unsafe { std::mem::transmute::<[u8; SIZE], Op>(op.to_le_bytes()) }
    });
    if at > bytes.len() {
        return Err(fail());
    }
    Ok(code)
}

/// The bytes of `op` in memory, with zeros where it has none.
fn op_bytes(op: &Op) -> [u8; SIZE] {
    let mut fields = Fields {
        op: std::ptr::from_ref(op).cast(),
        bytes: [0; SIZE],
    };
    op.serialize(&mut fields)
        .expect("an instruction has plain fields");
    // SAFETY: `Op` is `repr(u8)`.
    fields.bytes[0] = unsafe { *fields.op };
    fields.bytes
}

/// Gets the bytes of the fields it is told of, which are parts of `op`.
struct Fields {
    op: *const u8,
    bytes: [u8; SIZE],
}

impl ser::SerializeStructVariant for &mut Fields {
    type Ok = ();
    type Error = std::fmt::Error;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        _: &'static str,
        field: &T,
    ) -> Result<(), std::fmt::Error> {
        let from = std::ptr::from_ref(field).cast::<u8>();
        let at = from as usize - self.op as usize;
        let to = &mut self.bytes[at..at + size_of_val(field)];
        // SAFETY: the bytes of a number or a fieldless enum are all set.
        let from = unsafe {
            std::slice::from_raw_parts(from.cast::<MaybeUninit<u8>>(), to.len()).assume_init_ref()
        };
        to.copy_from_slice(from);
        Ok(())
    }
    fn end(self) -> Result<(), std::fmt::Error> {
        Ok(())
    }
}

/// What a value other than an instruction calls.
macro_rules! none {
    ($($name:ident($($arg:ty),*) -> $out:ty;)*) => {
        $(fn $name(self, $(_: $arg),*) -> Result<$out, std::fmt::Error> {
            Err(std::fmt::Error)
        })*
    };
}

type No = Impossible<(), std::fmt::Error>;

impl<'a> Serializer for &'a mut Fields {
    type Ok = ();
    type Error = std::fmt::Error;
    type SerializeSeq = No;
    type SerializeTuple = No;
    type SerializeTupleStruct = No;
    type SerializeTupleVariant = No;
    type SerializeMap = No;
    type SerializeStruct = No;
    type SerializeStructVariant = &'a mut Fields;

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self, std::fmt::Error> {
        Ok(self)
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
    ) -> Result<(), std::fmt::Error> {
        Ok(())
    }

    none! {
        serialize_bool(bool) -> ();
        serialize_i8(i8) -> ();
        serialize_i16(i16) -> ();
        serialize_i32(i32) -> ();
        serialize_i64(i64) -> ();
        serialize_u8(u8) -> ();
        serialize_u16(u16) -> ();
        serialize_u32(u32) -> ();
        serialize_u64(u64) -> ();
        serialize_f32(f32) -> ();
        serialize_f64(f64) -> ();
        serialize_char(char) -> ();
        serialize_str(&str) -> ();
        serialize_bytes(&[u8]) -> ();
        serialize_none() -> ();
        serialize_unit() -> ();
        serialize_unit_struct(&'static str) -> ();
        serialize_seq(Option<usize>) -> No;
        serialize_tuple(usize) -> No;
        serialize_tuple_struct(&'static str, usize) -> No;
        serialize_tuple_variant(&'static str, u32, &'static str, usize) -> No;
        serialize_map(Option<usize>) -> No;
        serialize_struct(&'static str, usize) -> No;
    }

    fn serialize_some<T: ?Sized + Serialize>(self, _: &T) -> Result<(), std::fmt::Error> {
        Err(std::fmt::Error)
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: &T,
    ) -> Result<(), std::fmt::Error> {
        Err(std::fmt::Error)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), std::fmt::Error> {
        Err(std::fmt::Error)
    }
}

struct Bytes<'a>(&'a [u8]);

impl Serialize for Bytes<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(self.0)
    }
}

/// [`Bytes`] where they are.
struct Read<'a>(&'a [u8]);

impl<'de> Deserialize<'de> for Read<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = Read<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bytes")
            }
            fn visit_borrowed_bytes<E: de::Error>(self, v: &'de [u8]) -> Result<Read<'de>, E> {
                Ok(Read(v))
            }
        }
        d.deserialize_bytes(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bytecode::{ConvOp, Function, MathOp, PrimKind},
        mir::table::Table,
    };

    #[test]
    fn code_is_read_as_it_was_written() {
        let ops = [
            Op::ConstI32 { d: 1, v: -2 },
            Op::ConstI32 {
                d: 256,
                v: i32::MIN,
            },
            Op::Math {
                op: MathOp::Max,
                d: 65535,
                a: 255,
                b: 0,
            },
            Op::Conv {
                op: ConvOp::F64ToStr,
                d: 3,
                s: 0x1200,
            },
            Op::TypeOf {
                d: 1,
                s: 2,
                prim: None,
            },
            Op::TypeOf {
                d: 1,
                s: 2,
                prim: Some(PrimKind::Bool),
            },
            Op::JmpLtI32 {
                a: 1,
                b: 2,
                rel: -7,
            },
            Op::Jmp { t: 0x01_00_02_00 },
            Op::RetVoid,
            Op::Unreachable,
        ];
        // (Of each length, as the last ones are read otherwise.)
        let funcs: Vec<Function> = (0..=ops.len() * 2)
            .map(|n| Function {
                n_regs: 1,
                n_params: 0,
                ret: None,
                code: ops.iter().cycle().take(n).copied().collect(),
                ext: Items::default(),
                arg_pool: Items::default(),
                ptr_regs: Items::default(),
                handlers: Items::default(),
                loops: Items::default(),
            })
            .collect();
        let table = Table::new(&funcs);
        for (i, f) in funcs.iter().enumerate() {
            assert_eq!(table[i], *f);
            assert_eq!(table.unpack(i), *f);
        }
    }
}
