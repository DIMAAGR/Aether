use super::*;
use crate::core::constants::android::content as content_types;

impl Collection {
    pub(super) fn holds(self, item: &Item) -> bool {
        match self {
            Self::Files => true,
            Self::Images => item.media == Some(TYPE_IMAGE),
            Self::Video => item.media == Some(TYPE_VIDEO),
            Self::Audio => item.media == Some(TYPE_AUDIO),
            Self::Downloads => item.media.is_some() && downloaded(item),
        }
    }

    /// `MediaStore.*.CONTENT_TYPE`.
    pub(super) fn kind(self) -> Option<&'static str> {
        Some(match self {
            Self::Files => return None,
            Self::Images => "vnd.android.cursor.dir/image",
            Self::Video => "vnd.android.cursor.dir/video",
            Self::Audio => "vnd.android.cursor.dir/audio",
            Self::Downloads => "vnd.android.cursor.dir/download",
        })
    }

    /// Null columns that only this collection declares.
    fn extras(self) -> &'static [&'static str] {
        match self {
            Self::Images => &[
                "description",
                "picasa_id",
                "latitude",
                "longitude",
                "f_number",
                "iso",
                "exposure_time",
                "scene_capture_type",
                "mini_thumb_magic",
                "isprivate",
            ],
            Self::Video => &[
                "description",
                "language",
                "latitude",
                "longitude",
                "color_transfer",
                "color_standard",
                "color_range",
                "tags",
                "category",
                "bookmark",
                "mini_thumb_magic",
                "isprivate",
            ],
            Self::Downloads => &["description", "download_uri", "referer_uri"],
            Self::Files | Self::Audio => &[],
        }
    }
}

pub(super) fn target(uri: &str) -> Result<Target, Refusal> {
    let unknown = || {
        Refusal::Exception(
            DB_ILLEGAL_ARGUMENT,
            "Unknown or unsupported URL".to_string(),
        )
    };
    let path = (uri.strip_prefix(content_types::MEDIA_PREFIX)).ok_or_else(unknown)?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.trim_end_matches('/').split('/');
    let empty = match parts.next() {
        Some("external" | VOLUME) => false,
        Some("internal") => true,
        volume => {
            return Err(Refusal::Exception(
                DB_ILLEGAL_ARGUMENT,
                format!("Volume {} not found", volume.unwrap_or("null")),
            ));
        }
    };
    let collection = match (parts.next(), parts.clone().next()) {
        (Some("file"), _) => Collection::Files,
        (Some("downloads"), _) => Collection::Downloads,
        (Some(group @ ("images" | "video" | "audio")), Some("media")) => {
            parts.next();
            match group {
                "images" => Collection::Images,
                "video" => Collection::Video,
                _ => Collection::Audio,
            }
        }
        _ => return Err(unknown()),
    };
    let id = (parts.next())
        .map(|id| id.parse().map_err(|_| unknown()))
        .transpose()?;
    if parts.next().is_some() {
        return Err(unknown());
    }
    Ok(Target {
        empty,
        collection,
        id,
    })
}

impl Selection {
    /// `DatabaseUtils.resolveQueryArgs`.
    pub(super) fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let mut selection = Self::default();
        let Some(extras) = PrivateExtras::read(request).map_err(malformed)? else {
            return Ok(selection);
        };
        let (mut columns, mut sorted, mut collated) = (Vec::new(), None, false);
        let (mut rows, mut offset) = (None, None);
        for (key, value) in extras.entries().map_err(malformed)? {
            let Some(name) = key.strip_prefix("android:query-arg-") else {
                continue;
            };
            match (name, value) {
                ("sql-selection", Extra::Text(text)) => selection.clause = Some(text),
                ("sql-selection-args", Extra::Strings(list)) => {
                    selection.arguments = list.into_iter().map(Value::Text).collect();
                }
                ("sql-group-by", Extra::Text(text)) => selection.group = Some(text),
                ("sql-having", Extra::Text(text)) => selection.having = Some(text),
                ("sql-sort-order", Extra::Text(text)) => selection.order = Some(text),
                ("sql-limit", Extra::Text(text)) => selection.limit = Some(text),
                ("sort-columns", Extra::Strings(list)) => columns = list,
                ("sort-direction", Extra::Integer(value)) => sorted = Some(value),
                // Collator.PRIMARY and SECONDARY.
                ("sort-collation", Extra::Integer(value)) => collated = matches!(value, 0 | 1),
                ("limit", Extra::Integer(value)) => rows = Some(value),
                ("offset", Extra::Integer(value)) => offset = Some(value),
                (_, Extra::Other) => {}
                _ => eprintln!("media: a query argument was not used"),
            }
        }
        let filled = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.is_empty());
        if !columns.is_empty() && !filled(&selection.order) {
            let collation = if collated { " COLLATE NOCASE" } else { "" };
            let direction = match sorted {
                Some(0) => " ASC",
                Some(1) => " DESC",
                _ => "",
            };
            selection.order = Some(columns.join(", ") + collation + direction);
        }
        if let Some(rows) = rows.filter(|_| !filled(&selection.limit)) {
            selection.limit = Some(match offset {
                Some(offset) => format!("{rows} OFFSET {offset}"),
                None => rows.to_string(),
            });
        }
        Ok(selection)
    }

    fn sql<'a>(&self, projection: impl Iterator<Item = &'a str> + Clone) -> String {
        let names = projection.clone().map(|name| name.len() + 2).sum::<usize>();
        let mut sql = String::with_capacity("SELECT  FROM files".len() + names);
        sql.push_str("SELECT ");
        for (index, column) in projection.enumerate() {
            if index != 0 {
                sql.push_str(", ");
            }
            sql.push_str(column);
        }
        sql.push_str(" FROM files");
        for (word, text, close) in [
            (" WHERE (", &self.clause, ")"),
            (" GROUP BY ", &self.group, ""),
            (" HAVING ", &self.having, ""),
            (" ORDER BY ", &self.order, ""),
            (" LIMIT ", &self.limit, ""),
        ] {
            if let Some(text) = text.as_ref().filter(|text| !text.is_empty()) {
                sql += word;
                sql += text;
                sql += close;
            }
        }
        sql
    }
}

/// `SQLiteQueryBuilder.computeSingleProjection`: a declared column, or an
/// aggregate, which SQLite then checks.
fn declared(column: &str, columns: &[(&str, Kind)]) -> bool {
    const AGGREGATES: [&str; 7] = ["avg", "count", "max", "min", "sum", "total", "group_concat"];
    columns.iter().any(|(name, _)| *name == column)
        || column.split_once('(').is_some_and(|(name, _)| {
            let name = name.trim_ascii();
            AGGREGATES
                .iter()
                .any(|item| name.eq_ignore_ascii_case(item))
        })
}

impl Media {
    pub(super) fn select(
        &self,
        target: &Target,
        projection: &[String],
        selection: &Selection,
    ) -> Result<table_query::Answer, Refusal> {
        let extras = target.collection.extras();
        let columns: Vec<_> = (COLUMNS.into_iter())
            .chain(UNKNOWN.iter().chain(extras).map(|name| (*name, Kind::Text)))
            .collect();
        if let Some(column) = projection.iter().find(|name| !declared(name, &columns)) {
            return Err(Refusal::Exception(
                DB_ILLEGAL_ARGUMENT,
                format!("Invalid column {column}"),
            ));
        }
        let items = self.items(target)?;
        let rows = items.iter().map(|item| row(item, extras.len()));
        // Only caller-supplied names require validation. The default is
        // exactly the schema already passed to the host table.
        let sql = if projection.is_empty() {
            selection.sql(columns.iter().map(|(name, _)| *name))
        } else {
            selection.sql(projection.iter().map(String::as_str))
        };
        table_query::select(&columns, rows, &sql, &selection.arguments).map_err(|failure| {
            match failure {
                Failure::Statement(reason) => Refusal::Exception(DB_SQLITE, reason),
                Failure::Host(error) => failed(error),
            }
        })
    }
}
