//! Minimal GGUF metadata reader: how much KV cache one token of context costs and what context
//! length the model was trained for. Only the header and metadata are read; tensor data is never
//! touched, so this is cheap even for multi-gigabyte models.

use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

/// The GGUF magic: "GGUF" in little-endian.
const MAGIC: u32 = 0x4655_4747;
/// A sane upper bound for a metadata array (tokenizer vocabularies are ~10^5 items).
const MAX_ARRAY: u64 = 10_000_000;
/// Metadata keys are short; a longer one means the file is not what we expect.
const MAX_KEY: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelShape {
    /// KV cache bytes per one token of context, FP16.
    pub kv_per_token: u64,
    /// The context length from the model metadata, if present.
    pub trained_ctx: Option<u64>,
}

/// Reads the model shape from a GGUF file. `None` means the file is not GGUF, is damaged, or does
/// not carry the architecture keys; the caller then falls back to a conservative estimate.
pub fn model_shape(path: &Path) -> Option<ModelShape> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    read_shape(&mut reader)
}

#[derive(Default)]
struct Fields {
    block_count: Option<u64>,
    head_count: Option<u64>,
    head_count_kv: Option<u64>,
    key_length: Option<u64>,
    value_length: Option<u64>,
    embedding_length: Option<u64>,
    context_length: Option<u64>,
}

impl Fields {
    fn set(&mut self, key: &str, value: u64) {
        // `head_count_kv` must be checked before `head_count`: both end with "head_count".
        if key.ends_with(".block_count") {
            self.block_count = Some(value);
        } else if key.ends_with(".attention.head_count_kv") {
            self.head_count_kv = Some(self.head_count_kv.map_or(value, |v| v.max(value)));
        } else if key.ends_with(".attention.head_count") {
            self.head_count = Some(value);
        } else if key.ends_with(".attention.key_length") {
            self.key_length = Some(value);
        } else if key.ends_with(".attention.value_length") {
            self.value_length = Some(value);
        } else if key.ends_with(".embedding_length") {
            self.embedding_length = Some(value);
        } else if key.ends_with(".context_length") {
            self.context_length = Some(value);
        }
    }

    /// Stop early once every field we need has been seen. `head_count_kv` and `context_length` may
    /// be absent in unusual files; then the whole metadata block is read, which is still cheap.
    fn complete(&self) -> bool {
        self.block_count.is_some()
            && self.head_count.is_some()
            && self.head_count_kv.is_some()
            && self.context_length.is_some()
            && (self.embedding_length.is_some() || (self.key_length.is_some() && self.value_length.is_some()))
    }

    fn shape(&self) -> Option<ModelShape> {
        let layers = self.block_count?;
        let heads = self.head_count?;
        if layers == 0 || heads == 0 {
            return None;
        }
        let kv_heads = self.head_count_kv.unwrap_or(heads).max(1);
        let key = self.key_length.or_else(|| self.embedding_length.map(|n| n / heads)).filter(|n| *n > 0)?;
        let value = self.value_length.unwrap_or(key);
        let kv_per_token = layers.checked_mul(kv_heads)?.checked_mul(key.checked_add(value)?)?.checked_mul(2)?;
        Some(ModelShape { kv_per_token, trained_ctx: self.context_length.filter(|n| *n > 0) })
    }
}

fn read_shape(reader: &mut impl Read) -> Option<ModelShape> {
    if read_u32(reader)? != MAGIC {
        return None;
    }
    let version = read_u32(reader)?;
    if !(2..=3).contains(&version) {
        return None;
    }
    let _tensor_count = read_u64(reader)?;
    let meta_count = read_u64(reader)?;
    if meta_count > 1_000_000 {
        return None;
    }
    let mut fields = Fields::default();
    for _ in 0..meta_count {
        if fields.complete() {
            break;
        }
        let key = read_key(reader)?;
        let value_type = read_u32(reader)?;
        // Only `head_count_kv` can be an array we care about; other arrays are skipped.
        let want_array = key.ends_with(".attention.head_count_kv");
        if let Some(value) = read_meta_value(reader, value_type, want_array)? {
            fields.set(&key, value);
        }
    }
    fields.shape()
}

/// Reads one metadata value and returns its number (the maximum for an integer array), or None
/// for strings and arrays we do not need. The value is always consumed.
fn read_meta_value(reader: &mut impl Read, value_type: u32, want_array: bool) -> Option<Option<u64>> {
    match value_type {
        0..=7 | 10..=12 => Some(Some(read_scalar(reader, value_type)?)),
        8 => {
            let len = read_u64(reader)?;
            skip(reader, len)?;
            Some(None)
        }
        9 => {
            let elem_type = read_u32(reader)?;
            let len = read_u64(reader)?;
            if len > MAX_ARRAY {
                return None;
            }
            if want_array && is_number(elem_type) {
                let mut max = 0;
                for _ in 0..len {
                    max = max.max(read_scalar(reader, elem_type)?);
                }
                Some(Some(max))
            } else {
                skip_array(reader, elem_type, len)?;
                Some(None)
            }
        }
        _ => None,
    }
}

fn is_number(value_type: u32) -> bool {
    matches!(value_type, 0..=7 | 10..=12)
}

fn fixed_size(value_type: u32) -> Option<u64> {
    match value_type {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn read_scalar(reader: &mut impl Read, value_type: u32) -> Option<u64> {
    Some(match value_type {
        0 | 7 => read_u8(reader)? as u64,
        1 => read_u8(reader)? as i8 as u64,
        2 => read_u16(reader)? as u64,
        3 => read_u16(reader)? as i16 as u64,
        4 => read_u32(reader)? as u64,
        5 => read_u32(reader)? as i32 as u64,
        6 => {
            read_u32(reader)?;
            0
        }
        10 => read_u64(reader)?,
        11 => read_u64(reader)? as i64 as u64,
        12 => {
            read_u64(reader)?;
            0
        }
        _ => return None,
    })
}

fn read_key(reader: &mut impl Read) -> Option<String> {
    let len = read_u64(reader)?;
    if len > MAX_KEY {
        return None;
    }
    let mut bytes = vec![0u8; len as usize];
    reader.read_exact(&mut bytes).ok()?;
    String::from_utf8(bytes).ok()
}

fn skip_array(reader: &mut impl Read, elem_type: u32, len: u64) -> Option<()> {
    if len > MAX_ARRAY {
        return None;
    }
    if let Some(size) = fixed_size(elem_type) {
        return skip(reader, len.checked_mul(size)?);
    }
    match elem_type {
        8 => {
            for _ in 0..len {
                let item_len = read_u64(reader)?;
                skip(reader, item_len)?;
            }
        }
        9 => {
            for _ in 0..len {
                let inner_type = read_u32(reader)?;
                let inner_len = read_u64(reader)?;
                skip_array(reader, inner_type, inner_len)?;
            }
        }
        _ => return None,
    }
    Some(())
}

fn skip(reader: &mut impl Read, len: u64) -> Option<()> {
    let mut left = len;
    let mut buf = [0u8; 8192];
    while left > 0 {
        let want = left.min(buf.len() as u64) as usize;
        reader.read_exact(&mut buf[..want]).ok()?;
        left -= want as u64;
    }
    Some(())
}

fn read_u8(reader: &mut impl Read) -> Option<u8> {
    let mut b = [0u8; 1];
    reader.read_exact(&mut b).ok()?;
    Some(b[0])
}

fn read_u16(reader: &mut impl Read) -> Option<u16> {
    let mut b = [0u8; 2];
    reader.read_exact(&mut b).ok()?;
    Some(u16::from_le_bytes(b))
}

fn read_u32(reader: &mut impl Read) -> Option<u32> {
    let mut b = [0u8; 4];
    reader.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_u64(reader: &mut impl Read) -> Option<u64> {
    let mut b = [0u8; 8];
    reader.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn put_key(out: &mut Vec<u8>, key: &str) {
        out.extend((key.len() as u64).to_le_bytes());
        out.extend(key.as_bytes());
    }

    fn put_u32(out: &mut Vec<u8>, key: &str, value: u32) {
        put_key(out, key);
        out.extend(4u32.to_le_bytes());
        out.extend(value.to_le_bytes());
    }

    fn put_u32_array(out: &mut Vec<u8>, key: &str, values: &[u32]) {
        put_key(out, key);
        out.extend(9u32.to_le_bytes());
        out.extend(4u32.to_le_bytes());
        out.extend((values.len() as u64).to_le_bytes());
        for value in values {
            out.extend(value.to_le_bytes());
        }
    }

    fn put_string(out: &mut Vec<u8>, key: &str, value: &str) {
        put_key(out, key);
        out.extend(8u32.to_le_bytes());
        out.extend((value.len() as u64).to_le_bytes());
        out.extend(value.as_bytes());
    }

    fn header(meta_count: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(MAGIC.to_le_bytes());
        out.extend(3u32.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        out.extend(meta_count.to_le_bytes());
        out
    }

    #[test]
    fn computes_kv_cache_from_architecture_metadata() {
        let mut file = header(7);
        put_string(&mut file, "general.architecture", "qwen3");
        put_u32(&mut file, "qwen3.block_count", 12);
        put_u32(&mut file, "qwen3.attention.head_count", 16);
        put_u32(&mut file, "qwen3.attention.head_count_kv", 4);
        put_u32(&mut file, "qwen3.attention.key_length", 64);
        put_u32(&mut file, "qwen3.attention.value_length", 64);
        put_u32(&mut file, "qwen3.context_length", 32768);

        let shape = read_shape(&mut Cursor::new(file)).expect("metadata is valid");
        assert_eq!(shape.kv_per_token, 12 * 4 * (64 + 64) * 2);
        assert_eq!(shape.trained_ctx, Some(32768));
    }

    #[test]
    fn a_per_layer_head_count_takes_the_largest_layer() {
        let mut file = header(6);
        put_string(&mut file, "general.architecture", "gemma3");
        put_u32(&mut file, "gemma3.block_count", 10);
        put_u32(&mut file, "gemma3.attention.head_count", 16);
        put_u32_array(&mut file, "gemma3.attention.head_count_kv", &[1, 8, 4]);
        put_u32(&mut file, "gemma3.embedding_length", 1024);
        put_u32(&mut file, "gemma3.context_length", 8192);

        let shape = read_shape(&mut Cursor::new(file)).expect("metadata is valid");
        // head dimension = 1024 / 16 = 64; the largest KV head count is 8.
        assert_eq!(shape.kv_per_token, 10 * 8 * (64 + 64) * 2);
        assert_eq!(shape.trained_ctx, Some(8192));
    }

    #[test]
    fn a_foreign_or_truncated_file_is_not_trusted() {
        assert_eq!(read_shape(&mut Cursor::new(b"not a gguf file")), None);
        let mut file = header(1);
        put_string(&mut file, "general.architecture", "qwen3");
        assert_eq!(read_shape(&mut Cursor::new(file)), None);
    }
}
