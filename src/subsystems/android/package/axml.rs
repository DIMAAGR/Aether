//! Leitura do XML binário do Android (`ResXMLTree`), usado pelo
//! `AndroidManifest.xml` compilado.
//!
//! O formato é uma sequência de chunks `ResChunk_header` (tipo, tamanho do
//! cabeçalho, tamanho total). Cada chunk é conferido contra os limites do
//! chunk pai antes de ser lido. Esta leitura devolve só os eventos de
//! início e fim de elemento, com atributos já resolvidos.
//! [Formato no AOSP](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/androidfw/include/androidfw/ResourceTypes.h)

use crate::core::constants::android::resources::{TYPE_INT_BOOLEAN, TYPE_REFERENCE, TYPE_STRING};

use crate::shared::codecs::binary::little_endian::{u16_at, u32_at};
use std::sync::Arc;

const RES_STRING_POOL_TYPE: u16 = 0x0001;
const RES_XML_TYPE: u16 = 0x0003;
const RES_XML_START_NAMESPACE_TYPE: u16 = 0x0100;
const RES_XML_END_NAMESPACE_TYPE: u16 = 0x0101;
const RES_XML_START_ELEMENT_TYPE: u16 = 0x0102;
const RES_XML_END_ELEMENT_TYPE: u16 = 0x0103;
const RES_XML_CDATA_TYPE: u16 = 0x0104;
const RES_XML_RESOURCE_MAP_TYPE: u16 = 0x0180;

const UTF8_FLAG: u32 = 1 << 8;
const NO_INDEX: u32 = 0xffff_ffff;
const CHUNK_HEADER: usize = 8;
const NODE_HEADER: usize = 16;
const ATTR_EXT: usize = 20;
const ATTRIBUTE_SIZE: usize = 20;

const TYPE_INT_DEC: u8 = 0x10;
const TYPE_INT_HEX: u8 = 0x11;

pub(super) type AxmlResult<T> = Result<T, String>;

/// Valor de atributo resolvido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Reference(u32),
    FloatBits(u32),
    Color(u32),
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attribute {
    /// Shared by the attributes of one document, which rarely name a second one.
    pub(super) namespace: Option<Arc<str>>,
    pub(super) name: String,
    /// Identificador do recurso do atributo, pelo mapa de recursos.
    pub(super) resource_id: Option<u32>,
    pub(super) value: Value,
}

#[derive(Clone, Debug)]
pub(super) enum Event {
    Start {
        name: String,
        attributes: Vec<Attribute>,
    },
    End {
        name: String,
    },
}

/// Lê o documento inteiro e devolve os eventos de elemento em ordem.
pub(super) fn parse(bytes: &[u8]) -> AxmlResult<Vec<Event>> {
    parse_xml(bytes, false)
}

#[cfg(feature = "keystore")]
pub(super) fn drawable(bytes: &[u8]) -> AxmlResult<Vec<Event>> {
    parse_xml(bytes, true)
}

fn parse_xml(bytes: &[u8], drawable: bool) -> AxmlResult<Vec<Event>> {
    // A small drawable can reference the same large pooled string many
    // times. Limit expanded strings before building the entire event list.
    let mut budget = if drawable { Some(512usize << 10) } else { None };
    if bytes.len() < CHUNK_HEADER {
        return Err(format!(
            "{} bytes; o XML binário exige ao menos 8",
            bytes.len()
        ));
    }
    let (kind, header, size) = chunk_header(bytes, 0, bytes.len())?;
    if kind != RES_XML_TYPE || header != CHUNK_HEADER {
        return Err("não é XML binário do Android (RES_XML_TYPE)".into());
    }

    let mut strings = None;
    let mut resource_map: &[u8] = &[];
    let mut namespace = None;
    let mut events = Vec::new();
    let mut at = header;
    while at < size {
        let (kind, header, chunk_size) = chunk_header(bytes, at, size)?;
        let chunk = &bytes[at..at + chunk_size];
        match kind {
            RES_STRING_POOL_TYPE if strings.is_none() => {
                strings = Some(StringPool::parse(chunk, header)?);
            }
            RES_XML_RESOURCE_MAP_TYPE => resource_map = &chunk[header..],
            RES_XML_START_ELEMENT_TYPE | RES_XML_END_ELEMENT_TYPE => {
                let pool = strings
                    .as_ref()
                    .ok_or("elemento antes do pool de strings")?;
                if drawable && events.len() >= 512 {
                    return Err("drawable com eventos demais".into());
                }
                events.push(element(
                    chunk,
                    header,
                    kind,
                    pool,
                    resource_map,
                    &mut budget,
                    &mut namespace,
                )?);
            }
            RES_XML_START_NAMESPACE_TYPE | RES_XML_END_NAMESPACE_TYPE | RES_XML_CDATA_TYPE => {}
            other => return Err(format!("chunk {other:#06x} inesperado no XML")),
        }
        at += chunk_size;
    }
    Ok(events)
}

/// Lê e confere um `ResChunk_header` em `at`, contido em `[at, limit)`.
pub(super) fn chunk_header(
    bytes: &[u8],
    at: usize,
    limit: usize,
) -> AxmlResult<(u16, usize, usize)> {
    if at + CHUNK_HEADER > limit {
        return Err(format!("chunk em {at:#x} truncado"));
    }
    let kind = u16_at(bytes, at);
    let header = u16_at(bytes, at + 2) as usize;
    let size = u32_at(bytes, at + 4) as usize;
    if header < CHUNK_HEADER || header > size || at.saturating_add(size) > limit {
        return Err(format!(
            "chunk {kind:#06x} em {at:#x} com tamanhos inválidos"
        ));
    }
    if size % 4 != 0 {
        return Err(format!("chunk {kind:#06x} em {at:#x} desalinhado"));
    }
    Ok((kind, header, size))
}

/// Only a drawable has a budget of text.
fn spend(budget: &mut Option<usize>, size: usize) -> AxmlResult<()> {
    if let Some(left) = budget {
        *left = left
            .checked_sub(size)
            .ok_or("drawable excede limite de texto")?;
    }
    Ok(())
}

fn element(
    chunk: &[u8],
    header: usize,
    kind: u16,
    pool: &StringPool<'_>,
    resource_map: &[u8],
    budget: &mut Option<usize>,
    known: &mut Option<(u32, Arc<str>)>,
) -> AxmlResult<Event> {
    let string = |index, budget: &mut Option<usize>| {
        let value = pool.get(index)?;
        spend(budget, value.len())?;
        Ok::<_, String>(value)
    };
    if header != NODE_HEADER || chunk.len() < NODE_HEADER + 8 {
        return Err("nó XML com cabeçalho inválido".into());
    }
    let ext = NODE_HEADER;
    let name = string(u32_at(chunk, ext + 4), budget)?;
    if kind == RES_XML_END_ELEMENT_TYPE {
        return Ok(Event::End { name });
    }
    if chunk.len() < ext + ATTR_EXT {
        return Err(format!("elemento `{name}` truncado"));
    }
    let start = ext + u16_at(chunk, ext + 8) as usize;
    let size = u16_at(chunk, ext + 10) as usize;
    let count = u16_at(chunk, ext + 12) as usize;
    if count > 0 && size < ATTRIBUTE_SIZE {
        return Err(format!("elemento `{name}` com atributos de {size} bytes"));
    }
    if start + count * size > chunk.len() {
        return Err(format!("atributos de `{name}` fora do elemento"));
    }

    let mut attributes = Vec::with_capacity(count);
    for i in 0..count {
        let a = &chunk[start + i * size..start + i * size + ATTRIBUTE_SIZE];
        let namespace = match u32_at(a, 0) {
            NO_INDEX => None,
            index => Some(match known {
                // The pool is immutable, so an equal index is the same text.
                // It still counts against the budget of the document.
                Some((last, text)) if *last == index => {
                    let text = text.clone();
                    spend(budget, text.len())?;
                    text
                }
                _ => known.insert((index, string(index, budget)?.into())).1.clone(),
            }),
        };
        let name_index = u32_at(a, 4);
        let raw = u32_at(a, 8);
        let data_type = a[15];
        let data = u32_at(a, 16);
        let value = match data_type {
            TYPE_STRING => Value::Str(string(data, budget)?),
            TYPE_INT_DEC | TYPE_INT_HEX => Value::Int(data as i32 as i64),
            TYPE_INT_BOOLEAN => Value::Bool(data != 0),
            TYPE_REFERENCE => Value::Reference(data),
            0x04 => Value::FloatBits(data),
            0x1c..=0x1f => Value::Color(data),
            _ if raw != NO_INDEX => Value::Str(string(raw, budget)?),
            _ => Value::Other,
        };
        let map_at = name_index as usize * 4;
        let resource_id = (map_at + 4 <= resource_map.len()).then(|| u32_at(resource_map, map_at));
        attributes.push(Attribute {
            namespace,
            name: string(name_index, budget)?,
            resource_id,
            value,
        });
    }
    Ok(Event::Start { name, attributes })
}

pub(super) struct StringPool<'a> {
    chunk: &'a [u8],
    count: usize,
    offsets_at: usize,
    strings_at: usize,
    utf8: bool,
}

impl<'a> StringPool<'a> {
    pub(super) fn parse(chunk: &'a [u8], header: usize) -> AxmlResult<Self> {
        if header < 28 {
            return Err("pool de strings com cabeçalho curto".into());
        }
        let count = u32_at(chunk, 8) as usize;
        let flags = u32_at(chunk, 16);
        let strings_at = u32_at(chunk, 20) as usize;
        let offsets_end = count
            .checked_mul(4)
            .and_then(|n| n.checked_add(header))
            .filter(|&end| end <= chunk.len())
            .ok_or("tabela de offsets do pool de strings fora do chunk")?;
        if count > 0 && (strings_at < offsets_end || strings_at > chunk.len()) {
            return Err("área de strings fora do chunk".into());
        }
        Ok(Self {
            chunk,
            count,
            offsets_at: header,
            strings_at,
            utf8: flags & UTF8_FLAG != 0,
        })
    }

    pub(super) fn get(&self, index: u32) -> AxmlResult<String> {
        let index = index as usize;
        if index >= self.count {
            return Err(format!("string {index} fora do pool de {}", self.count));
        }
        let offset = u32_at(self.chunk, self.offsets_at + index * 4) as usize;
        let at = self
            .strings_at
            .checked_add(offset)
            .filter(|&at| at < self.chunk.len())
            .ok_or_else(|| format!("string {index} fora do chunk"))?;
        let data = &self.chunk[at..];
        if self.utf8 {
            utf8_string(data)
        } else {
            utf16_string(data)
        }
        .ok_or_else(|| format!("string {index} truncada ou inválida"))
    }
}

/// Comprimento em 1 ou 2 bytes; o bit alto do primeiro indica 2 bytes.
fn utf8_length(data: &[u8], at: usize) -> Option<(usize, usize)> {
    let first = *data.get(at)? as usize;
    if first & 0x80 == 0 {
        return Some((first, 1));
    }
    let second = *data.get(at + 1)? as usize;
    Some((((first & 0x7f) << 8) | second, 2))
}

fn utf8_string(data: &[u8]) -> Option<String> {
    let (_, skip16) = utf8_length(data, 0)?;
    let (len, skip8) = utf8_length(data, skip16)?;
    let start = skip16 + skip8;
    let bytes = data.get(start..start + len)?;
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

fn utf16_string(data: &[u8]) -> Option<String> {
    if data.len() < 2 {
        return None;
    }
    let first = u16_at(data, 0) as usize;
    let (len, start): (usize, usize) = if first & 0x8000 == 0 {
        (first, 2)
    } else {
        if data.len() < 4 {
            return None;
        }
        (((first & 0x7fff) << 16) | u16_at(data, 2) as usize, 4)
    };
    let end = start.checked_add(len.checked_mul(2)?)?;
    let units = data.get(start..end)?.chunks_exact(2);
    // Names and values are mostly ASCII, one byte for each unit.
    let mut text = String::with_capacity(len);
    for c in char::decode_utf16(units.map(|c| u16::from_le_bytes([c[0], c[1]]))) {
        text.push(c.ok()?);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_string_lengths() {
        assert_eq!(
            utf8_string(&[3, 3, b'a', b'b', b'c', 0]).as_deref(),
            Some("abc")
        );
        assert_eq!(
            utf16_string(&[2, 0, b'o', 0, b'k', 0, 0, 0]).as_deref(),
            Some("ok")
        );
        assert_eq!(utf8_string(&[5, 5, b'a']), None);
        assert_eq!(utf16_string(&[0xff, 0x7f]), None);
    }

    #[test]
    fn rejects_non_xml_and_bad_chunks() {
        assert!(parse(b"<manifest/>").is_err());
        // RES_XML_TYPE declarando mais bytes do que existem.
        let mut doc = vec![0u8; 8];
        doc[0..2].copy_from_slice(&RES_XML_TYPE.to_le_bytes());
        doc[2..4].copy_from_slice(&8u16.to_le_bytes());
        doc[4..8].copy_from_slice(&64u32.to_le_bytes());
        assert!(parse(&doc).is_err());
    }
}
