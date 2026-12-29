use super::*;

impl Documents {
    /// One `MatrixCursor` row, as `FileSystemProvider.includeFile`.
    fn row(&mut self, uri: &str, projection: &[String]) -> Result<(Vec<String>, Row), Refusal> {
        const DEFAULT: [&str; 6] = [
            "document_id",
            "mime_type",
            "_display_name",
            "last_modified",
            "flags",
            "_size",
        ];
        const SUPPORTS_WRITE: i64 = 2;
        let entry = self.granted(uri, READ)?;
        let metadata = std::fs::symlink_metadata(&entry.path)
            .map_err(|_| Refusal::Exception(DB_FILE_NOT_FOUND, "document unavailable".into()))?;
        let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
        let columns: Vec<String> = if projection.is_empty() {
            DEFAULT.map(String::from).into()
        } else {
            projection.to_vec()
        };
        let row = (columns.iter())
            .map(|column| match column.as_str() {
                "document_id" => Value::Text(entry.id.clone()),
                "mime_type" => Value::Text(mime(&entry.path).into()),
                "_display_name" => Value::Text(name.to_string()),
                "last_modified" => Value::Integer(metadata.mtime() * 1000),
                "flags" => Value::Integer(if entry.modes & WRITE != 0 {
                    SUPPORTS_WRITE
                } else {
                    0
                }),
                "_size" => Value::Integer(metadata.len() as i64),
                _ => Value::Null,
            })
            .collect();
        Ok((columns, row))
    }

    fn serve(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(PROVIDER).map_err(malformed)?;
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == CREATE_CANCELLATION_SIGNAL {
            reply.null_binder();
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        skip_attribution(&mut request).map_err(malformed)?;
        if !matches!(
            call.code,
            QUERY
                | GET_TYPE
                | OPEN_FILE
                | OPEN_ASSET_FILE
                | OPEN_TYPED_ASSET_FILE
                | GET_STREAM_TYPES
                | CANONICALIZE
                | UNCANONICALIZE
                | CHECK_URI_PERMISSION
        ) {
            return Err(Refusal::Exception(
                DB_UNSUPPORTED,
                format!("document operation {}", call.code),
            ));
        }
        let uri = read_uri(&mut request)?;
        let mut offsets = Vec::new();
        match call.code {
            QUERY => {
                let projection = read_projection(&mut request)?;
                let (columns, row) = self.row(&uri, &projection)?;
                Cursors::default().describe(&columns, vec![row], &mut reply, &mut offsets)?;
            }
            GET_TYPE => {
                reply.string(mime(&self.granted(&uri, 0)?.path));
            }
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => {
                let argument = request.string().map_err(malformed)?;
                let mode = if call.code == OPEN_TYPED_ASSET_FILE {
                    typed(mime(&self.granted(&uri, READ)?.path), &argument)?;
                    "r"
                } else {
                    argument.as_str()
                };
                return Ok(opened(self.open(&uri, mode)?, mode, call.code, reply));
            }
            CHECK_URI_PERMISSION => {
                let _uid = request.i32().map_err(malformed)?;
                let modes = request.i32().map_err(malformed)? & (READ | WRITE);
                reply.i32(if self.granted(&uri, modes).is_ok() {
                    0
                } else {
                    -1
                });
            }
            GET_STREAM_TYPES => {
                reply.i32(-1);
            }
            // No canonical form.
            _ => {
                reply.i32(0);
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(in super::super) fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if let Some(reply) = greet(call.code) {
            return reply;
        }
        match self.serve(call) {
            Ok(parcel) => parcel,
            Err(Refusal::Exception(code, reason)) => {
                let mut reply = Writer::default();
                crate::android::binder::refusal::write_refusal(
                    &mut reply,
                    "documents",
                    call.code,
                    code,
                    &reason,
                );
                Parcel::new(reply.bytes, Vec::new())
            }
        }
    }

    pub(in super::super) fn name(&mut self, uri: &str) -> Option<String> {
        let name = self.find(uri)?.path.file_name()?;
        Some(name.to_string_lossy().into_owned())
    }

    pub(in super::super) fn kind(&mut self, uri: &str) -> Option<&'static str> {
        self.find(uri).map(|entry| mime(&entry.path))
    }
}
