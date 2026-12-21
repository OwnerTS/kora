//! Minimal zero-dependency CBOR encoder/decoder for the MandaLang plugin WIT ABI.

#[inline]
pub fn empty_map() -> Vec<u8> {
    vec![0xA0]
}

pub fn write_head(out: &mut Vec<u8>, major: u8, n: u64) {
    let p = major << 5;
    if n < 24 {
        out.push(p | n as u8);
    } else if n <= u8::MAX as u64 {
        out.push(p | 24);
        out.push(n as u8);
    } else if n <= u16::MAX as u64 {
        out.push(p | 25);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else if n <= u32::MAX as u64 {
        out.push(p | 26);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    } else {
        out.push(p | 27);
        out.extend_from_slice(&n.to_be_bytes());
    }
}

pub fn cbor_map(out: &mut Vec<u8>, len: usize) {
    write_head(out, 5, len as u64);
}

pub fn cbor_array(out: &mut Vec<u8>, len: usize) {
    write_head(out, 4, len as u64);
}

pub fn cbor_uint(out: &mut Vec<u8>, v: u64) {
    write_head(out, 0, v);
}

#[allow(dead_code)]
pub fn cbor_int(out: &mut Vec<u8>, v: i64) {
    if v >= 0 {
        write_head(out, 0, v as u64);
    } else {
        write_head(out, 1, (-1 - v) as u64);
    }
}

pub fn cbor_str(out: &mut Vec<u8>, s: &str) {
    write_head(out, 3, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

#[allow(dead_code)]
pub fn cbor_bytes(out: &mut Vec<u8>, b: &[u8]) {
    write_head(out, 2, b.len() as u64);
    out.extend_from_slice(b);
}

pub fn cbor_bool(out: &mut Vec<u8>, v: bool) {
    out.push(if v { 0xF5 } else { 0xF4 });
}

#[allow(dead_code)]
pub fn cbor_null(out: &mut Vec<u8>) {
    out.push(0xF6);
}

pub fn cbor_kv_uint(out: &mut Vec<u8>, k: &str, v: u64) {
    cbor_str(out, k);
    cbor_uint(out, v);
}

pub fn cbor_kv_str(out: &mut Vec<u8>, k: &str, v: &str) {
    cbor_str(out, k);
    cbor_str(out, v);
}

pub fn cbor_kv_bool(out: &mut Vec<u8>, k: &str, v: bool) {
    cbor_str(out, k);
    cbor_bool(out, v);
}

pub fn cbor_str_array(out: &mut Vec<u8>, items: &[&str]) {
    cbor_array(out, items.len());
    for s in items {
        cbor_str(out, s);
    }
}

/// Encodes a compiler diagnostic matching `PluginDiagnostic::from_cbor` in MandaLang.
pub fn encode_diag(
    level: &str,
    code: &str,
    file: &str,
    line: u64,
    col: u64,
    message: &str,
    help: Option<&str>,
) -> Vec<u8> {
    encode_diag_with_fix(level, code, file, line, col, message, help, None)
}

#[allow(clippy::too_many_arguments)]
pub fn encode_diag_with_fix(
    level: &str,
    code: &str,
    file: &str,
    line: u64,
    col: u64,
    message: &str,
    help: Option<&str>,
    fix: Option<(&str, u64, u64, u64, u64, &str)>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let count = 6 + usize::from(help.is_some()) + usize::from(fix.is_some());
    cbor_map(&mut out, count);
    cbor_kv_str(&mut out, "level", level);
    cbor_kv_str(&mut out, "code", code);
    cbor_kv_str(&mut out, "file", file);
    cbor_kv_uint(&mut out, "line", line);
    cbor_kv_uint(&mut out, "col", col);
    cbor_kv_str(&mut out, "message", message);
    if let Some(h) = help {
        cbor_kv_str(&mut out, "help", h);
    }
    if let Some((title, fl, fc, el, ec, new_text)) = fix {
        cbor_str(&mut out, "quick_fixes");
        cbor_array(&mut out, 1);
        cbor_map(&mut out, 7);
        cbor_kv_str(&mut out, "title", title);
        cbor_kv_str(&mut out, "file", file);
        cbor_kv_uint(&mut out, "line", fl);
        cbor_kv_uint(&mut out, "col", fc);
        cbor_kv_uint(&mut out, "end_line", el);
        cbor_kv_uint(&mut out, "end_col", ec);
        cbor_kv_str(&mut out, "new_text", new_text);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Bool(bool),
    Uint(u64),
    Int(i64),
    Float(f64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Val>),
    Map(Vec<(String, Val)>),
    Other,
}

impl Val {
    pub fn get(&self, key: &str) -> Option<&Val> {
        let Val::Map(entries) = self else {
            return None;
        };
        entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Val::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_u64(&self, key: &str) -> Option<u64> {
        match self.get(key)? {
            Val::Uint(u) => Some(*u),
            Val::Int(i) if *i >= 0 => Some(*i as u64),
            _ => None,
        }
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn get_array(&self, key: &str) -> Option<&[Val]> {
        match self.get(key)? {
            Val::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn get_bytes(&self, key: &str) -> Option<&[u8]> {
        match self.get(key)? {
            Val::Bytes(b) => Some(b.as_slice()),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Val::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

struct Dec<'a> {
    bytes: &'a [u8],
    pos: usize,
}

pub fn decode(bytes: &[u8]) -> Result<Val, String> {
    if bytes.is_empty() {
        return Err("empty cbor".to_string());
    }
    let mut d = Dec { bytes, pos: 0 };
    d.read()
}

impl<'a> Dec<'a> {
    fn rb(&mut self) -> Result<u8, String> {
        let b = *self.bytes.get(self.pos).ok_or("eof")?;
        self.pos += 1;
        Ok(b)
    }

    fn rx(&mut self, n: usize) -> Result<&'a [u8], String> {
        let e = self.pos.checked_add(n).ok_or("overflow")?;
        if e > self.bytes.len() {
            return Err("eof".to_string());
        }
        let s = &self.bytes[self.pos..e];
        self.pos = e;
        Ok(s)
    }

    fn rlen(&mut self, a: u8) -> Result<u64, String> {
        Ok(match a {
            0..=23 => a as u64,
            24 => self.rb()? as u64,
            25 => u16::from_be_bytes(self.rx(2)?.try_into().unwrap()) as u64,
            26 => u32::from_be_bytes(self.rx(4)?.try_into().unwrap()) as u64,
            27 => u64::from_be_bytes(self.rx(8)?.try_into().unwrap()),
            _ => return Err("bad cbor".to_string()),
        })
    }

    fn read(&mut self) -> Result<Val, String> {
        let h = self.rb()?;
        let (maj, addl) = (h >> 5, h & 0x1F);
        match maj {
            0 => Ok(Val::Uint(self.rlen(addl)?)),
            1 => {
                let raw = self.rlen(addl)?;
                let val = i64::try_from(raw)
                    .map(|n| -1 - n)
                    .unwrap_or(i64::MIN);
                Ok(Val::Int(val))
            }
            2 => {
                let l = self.rlen(addl)? as usize;
                let data = self.rx(l)?.to_vec();
                Ok(Val::Bytes(data))
            }
            3 => {
                let l = self.rlen(addl)? as usize;
                let s = std::str::from_utf8(self.rx(l)?).map_err(|_| "utf8")?;
                Ok(Val::Text(s.to_string()))
            }
            4 => {
                let l = self.rlen(addl)? as usize;
                let mut v = Vec::with_capacity(l.min(256));
                for _ in 0..l {
                    v.push(self.read()?);
                }
                Ok(Val::Array(v))
            }
            5 => {
                let l = self.rlen(addl)? as usize;
                let mut m = Vec::with_capacity(l.min(256));
                for _ in 0..l {
                    let k = match self.read()? {
                        Val::Text(s) => s,
                        _ => String::new(),
                    };
                    let v = self.read()?;
                    m.push((k, v));
                }
                Ok(Val::Map(m))
            }
            6 => {
                let _ = self.rlen(addl)?;
                let _ = self.read()?;
                Ok(Val::Other)
            }
            7 => match addl {
                20 => Ok(Val::Bool(false)),
                21 => Ok(Val::Bool(true)),
                22 | 23 => Ok(Val::Null),
                25 => {
                    let _ = self.rx(2)?;
                    Ok(Val::Float(0.0))
                }
                26 => {
                    let b: [u8; 4] = self.rx(4)?.try_into().unwrap();
                    Ok(Val::Float(f32::from_be_bytes(b) as f64))
                }
                27 => {
                    let b: [u8; 8] = self.rx(8)?.try_into().unwrap();
                    Ok(Val::Float(f64::from_be_bytes(b)))
                }
                _ => Ok(Val::Other),
            },
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_map_and_scalars() {
        let mut buf = Vec::new();
        cbor_map(&mut buf, 6);
        cbor_kv_str(&mut buf, "name", "kora");
        cbor_kv_uint(&mut buf, "abi_ver", 1);
        cbor_str(&mut buf, "neg");
        cbor_int(&mut buf, -42);
        cbor_kv_bool(&mut buf, "ok", true);
        cbor_str(&mut buf, "empty");
        cbor_null(&mut buf);
        cbor_str(&mut buf, "items");
        cbor_str_array(&mut buf, &["a", "b"]);

        let v = decode(&buf).expect("decode failed");
        assert_eq!(v.get_str("name"), Some("kora"));
        assert_eq!(v.get_u64("abi_ver"), Some(1));
        assert_eq!(v.get("neg"), Some(&Val::Int(-42)));
        assert_eq!(v.get_bool("ok"), Some(true));
        assert_eq!(v.get("empty"), Some(&Val::Null));
        let arr = v.get_array("items").expect("items array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0].as_str(), Some("a"));
        assert_eq!(arr[1].as_str(), Some("b"));
    }

    #[test]
    fn roundtrip_bytes_and_diag_with_fix() {
        let mut raw = Vec::new();
        cbor_map(&mut raw, 1);
        cbor_str(&mut raw, "bin");
        cbor_bytes(&mut raw, &[1, 2, 3, 255]);
        let v = decode(&raw).unwrap();
        assert_eq!(v.get_bytes("bin"), Some(&[1, 2, 3, 255][..]));

        let diag = encode_diag_with_fix(
            "error",
            "KORA002",
            "sample.manda",
            10,
            1,
            "missing @kora_component",
            Some("Add @kora_component"),
            Some(("Add @kora_component", 10, 1, 10, 1, "@kora_component\n")),
        );
        let dv = decode(&diag).unwrap();
        assert_eq!(dv.get_str("level"), Some("error"));
        assert_eq!(dv.get_str("code"), Some("KORA002"));
        assert_eq!(dv.get_u64("line"), Some(10));
        assert_eq!(dv.get_str("help"), Some("Add @kora_component"));
        let fixes = dv.get_array("quick_fixes").unwrap();
        assert_eq!(fixes.len(), 1);
        assert_eq!(fixes[0].get_str("title"), Some("Add @kora_component"));
        assert_eq!(fixes[0].get_str("new_text"), Some("@kora_component\n"));
    }

    #[test]
    fn rejects_empty_and_truncated() {
        assert!(decode(&[]).is_err());
        assert!(decode(&[0x65, b'a', b'b']).is_err());
    }
}
