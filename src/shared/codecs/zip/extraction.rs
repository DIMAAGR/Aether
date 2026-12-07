use super::{Entry, Method, ZipArchive, ZipError, ZipErrorKind};
use crate::shared::algorithms::checksum::crc32;
use std::borrow::Cow;

impl<'a> ZipArchive<'a> {
    /// Conteúdo descompactado de `entry`, com no máximo `limit` bytes.
    /// Confere o tamanho declarado e o CRC-32.
    pub(crate) fn read(&self, entry: &Entry, limit: u64) -> Result<Cow<'a, [u8]>, ZipError> {
        if entry.size > limit {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!(
                    "`{}` declara {} bytes; limite de extração {limit}",
                    entry.name, entry.size
                ),
            ));
        }
        // Limites conferidos em `parse_central`.
        let start = entry.data_offset as usize;
        let raw = &self.bytes[start..start + entry.compressed_size as usize];
        let data: Cow<'a, [u8]> = match entry.method {
            Method::Stored => Cow::Borrowed(raw),
            Method::Deflated => {
                // O limite usa o tamanho declarado: uma bomba que tente
                // produzir mais é interrompida pela descompressão.
                let inflated =
                    miniz_oxide::inflate::decompress_to_vec_with_limit(raw, entry.size as usize)
                        .map_err(|e| {
                            ZipError::new(
                                ZipErrorKind::Checksum,
                                format!(
                                    "`{}`: deflate inválido ou maior que o declarado ({:?})",
                                    entry.name, e.status
                                ),
                            )
                        })?;
                Cow::Owned(inflated)
            }
        };
        if data.len() as u64 != entry.size {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: {} bytes extraídos, {} declarados",
                    entry.name,
                    data.len(),
                    entry.size
                ),
            ));
        }
        let actual = crc32(&data);
        if actual != entry.crc32 {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: CRC-32 {actual:#010x}, declarado {:#010x}",
                    entry.name, entry.crc32
                ),
            ));
        }
        Ok(data)
    }
}
