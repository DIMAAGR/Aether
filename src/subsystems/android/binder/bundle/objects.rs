//! Keep the object table paired with the spans it describes.
use super::*;

impl PrivateExtras {
    /// The count of the entries and the entries.
    pub(crate) fn of(body: Vec<u8>) -> Self {
        Self {
            body: body.into(),
            ..Default::default()
        }
    }

    pub(crate) fn read(request: &mut Reader<'_>) -> io::Result<Option<Self>> {
        let Some(data) = envelope(request)? else {
            return Ok(None);
        };
        Self::from_field(request, data).map(Some)
    }

    /// A locally written body, with positions relative to its first byte.
    /// No outer envelope exists yet. Apply the same checks as for a received body.
    pub(crate) fn from_body_with_objects(body: &[u8], objects: &[u64]) -> io::Result<Self> {
        let mut request = Reader::with_objects(body, objects);
        let data = request.take(body.len())?;
        if !data.is_empty() {
            validate_body(data)?;
        }
        Self::from_field(&request, data)
    }

    fn from_field(request: &Reader<'_>, data: &[u8]) -> io::Result<Self> {
        use super::super::wire::Binder;

        if data.len() > super::super::MAX_PARCEL {
            return Err(invalid());
        }
        // Keep one entry per occurrence for hold/release. A listed null has
        // a place on the wire but never needs a node owner's permission.
        let mut local_binders = Vec::new();
        let mut handles = Vec::new();
        for (at, object) in request.objects_in(data) {
            match object {
                Binder::Null => local_binders.push((at, 0)),
                Binder::Local(node) => local_binders.push((at, node)),
                Binder::Handle(handle) => handles.push((at, handle)),
            }
        }
        Ok(Self {
            body: data.into(),
            local_binders: local_binders.into(),
            handles: handles.into(),
            kept: None,
        })
    }

    /// The references inside, each as often as it is there.
    pub(crate) fn handles(&self) -> Vec<u32> {
        self.handles.iter().map(|(_, handle)| *handle).collect()
    }

    /// The objects of this session inside.
    pub(crate) fn nodes(&self) -> Vec<u64> {
        self.local_binders.iter().map(|(_, node)| *node).collect()
    }

    /// How many objects of `objects` are not one that [`Self::keep`] passes on.
    pub(crate) fn strange(&self, objects: usize, owned: impl Fn(u64) -> bool) -> bool {
        let known = (self.local_binders.iter())
            .filter(|(_, node)| *node == 0 || owned(*node))
            .count();
        known + self.handles.len() != objects
    }

    /// From now on the copies carry these references and the nodes `owned`.
    pub(crate) fn keep(&mut self, references: Arc<Kept>, owned: impl Fn(u64) -> bool) {
        let nodes = (self.local_binders.iter())
            .filter(|(_, node)| *node != 0 && owned(*node))
            .map(|(at, _)| *at);
        self.kept = Some(Keeping {
            offsets: nodes.chain(self.handles.iter().map(|(at, _)| *at)).collect(),
            _references: references,
        });
    }

    /// `Intent.fillIn` of the extras: these, and those of `other` under keys
    /// that are not here. `None` when a value has no known length, or when
    /// `other` brings an object, whose place would change.
    pub(crate) fn filled(mut self, other: Self) -> Option<Self> {
        if !other.local_binders.is_empty() || !other.handles.is_empty() {
            return None;
        }
        if self.body.is_empty() {
            return Some(other);
        }
        // Validate both bodies even when every incoming key is shadowed.
        // Keep the original allocation and references until a key is added.
        let mut body = None;
        let count = {
            let own = self.spans(true).ok()?;
            let mut count = own.len();
            for entry in other.spans(true).ok()? {
                if own.iter().all(|kept| kept.key != entry.key) {
                    body.get_or_insert_with(|| self.body.to_vec())
                        .extend_from_slice(&other.body[entry.span]);
                    count += 1;
                }
            }
            i32::try_from(count)
                .ok()
                .filter(|count| *count <= MAX_ENTRIES)?
        };
        if let Some(mut body) = body {
            body[..4].copy_from_slice(&count.to_le_bytes());
            self.body = body.into();
        }
        Some(self)
    }

    /// The entries that an intent for the system may carry. A value without a
    /// known length ends the read with an error, never a guess.
    pub(crate) fn entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        Ok(self
            .spans(false)?
            .into_iter()
            .map(|entry| (entry.key, entry.value.unwrap_or(Extra::Other)))
            .collect())
    }

    /// The same, where an array or a map of the app may be there and is skipped.
    pub(crate) fn asked_entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        let entries = self.spans(true)?.into_iter();
        Ok(entries.map(|entry| (entry.key, entry.value.unwrap_or(Extra::Other))).collect())
    }

    /// Every entry with a value, of all the kinds whose length is known.
    pub(crate) fn whole_entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        let entries = self.spans(true)?.into_iter();
        Ok(entries.filter_map(|entry| Some((entry.key, entry.value?))).collect())
    }

    fn spans(&self, nested: bool) -> io::Result<Vec<Entry<'_>>> {
        if self.body.is_empty() {
            return Ok(Vec::new());
        }
        let mut body = Reader::new(&self.body);
        let count = body.i32()?;
        if !(0..=MAX_ENTRIES).contains(&count) {
            return Err(invalid());
        }
        let sized = |body: &mut Reader<'_>| {
            let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
            body.take(length).map(drop)
        };
        let entries = (0..count)
            .map(|_| {
                let start = body.position() as usize;
                let key = body.string()?;
                let value = match body.i32()? {
                    VAL_NULL => None,
                    VAL_STRING => body.nullable_string()?.map(Extra::Text),
                    VAL_CHARSEQUENCE => text(&mut body)?.map(Extra::Text),
                    VAL_INTEGER => Some(Extra::Integer(body.i32()?)),
                    VAL_BOOLEAN => Some(Extra::Boolean(body.i32()? != 0)),
                    VAL_FLOAT => {
                        body.i32()?;
                        Some(Extra::Other)
                    }
                    VAL_LONG => Some(Extra::Long(body.i64()?)),
                    VAL_STRINGARRAY => {
                        let count = body.i32()?;
                        if !(0..=MAX_STRINGS).contains(&count) {
                            return Err(invalid());
                        }
                        let strings = (0..count).map(|_| body.string());
                        Some(Extra::Strings(strings.collect::<io::Result<_>>()?))
                    }
                    VAL_PARCELABLE => {
                        let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                        Some(Extra::Parcelable(body.take(length)?))
                    }
                    VAL_LIST => {
                        let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                        let list = parcelables(body.take(length)?);
                        Some(list.map_or(Extra::Other, Extra::Parcelables))
                    }
                    VAL_MAP | VAL_SPARSEARRAY | VAL_PARCELABLEARRAY | VAL_OBJECTARRAY
                    | VAL_SERIALIZABLE | VAL_BYTEARRAY
                        if nested =>
                    {
                        sized(&mut body)?;
                        Some(Extra::Other)
                    }
                    VAL_INTARRAY if nested => {
                        let bytes = usize::try_from(body.i32()?).ok();
                        body.take(bytes.and_then(|n| n.checked_mul(4)).ok_or_else(invalid)?)?;
                        Some(Extra::Other)
                    }
                    VAL_BUNDLE if nested => envelope(&mut body)?.map(|_| Extra::Other),
                    _ => return Err(ErrorKind::Unsupported.into()),
                };
                Ok(Entry {
                    key,
                    value,
                    span: start..body.position() as usize,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        if nested && !body.is_empty() {
            return Err(invalid());
        }
        Ok(entries)
    }

    /// Visit present values before opening the first child with this key.
    /// A null first occurrence still wins. Resolve it after the visitor so
    /// filter errors precede rejection of any objects inside the child.
    pub(crate) fn visit_with_inner(
        &self,
        key: &str,
        mut visit: impl FnMut(String, Extra<'_>) -> io::Result<()>,
    ) -> io::Result<Option<Self>> {
        let mut child = None;
        for entry in self.spans(true)? {
            if child.is_none() && entry.key == key {
                child = Some(entry.span);
            }
            if let Some(value) = entry.value {
                visit(entry.key, value)?;
            }
        }
        let Some(range) = child else {
            return Ok(None);
        };
        let span = range.start as u64..range.end as u64;
        let mut places = (self.local_binders.iter().map(|(at, _)| at))
            .chain(self.handles.iter().map(|(at, _)| at));
        if places.any(|at| span.contains(at)) {
            return Err(ErrorKind::Unsupported.into());
        }
        let mut value = Reader::new(&self.body[range]);
        value.string()?;
        match value.i32()? {
            VAL_BUNDLE => Self::read(&mut value),
            VAL_NULL => Ok(None),
            _ => Err(invalid()),
        }
    }

    /// Where the objects of `value` are in it, one of the parcelables here.
    pub(crate) fn objects_in(&self, value: &[u8]) -> Vec<u64> {
        let offset = (value.as_ptr() as usize).checked_sub(self.body.as_ptr() as usize);
        let Some(start) = offset.filter(|start| start + value.len() <= self.body.len()) else {
            return Vec::new();
        };
        let span = start as u64..(start + value.len()) as u64;
        (self.local_binders.iter().map(|(at, _)| *at))
            .chain(self.handles.iter().map(|(at, _)| *at))
            .filter(|at| span.contains(at))
            .map(|at| at - span.start)
            .collect()
    }

    /// The same Bundle without the keys `removed`, and with those of `added`
    /// in place of what they had. The rest stays byte for byte, and nobody
    /// keeps its references yet.
    pub(crate) fn with(&self, removed: &[&str], added: &[(&str, Extra<'_>)]) -> io::Result<Self> {
        // A retained entry may change position after the stable hash sort.
        // Rebase each occurrence directly into the final tables in wire order.
        fn relocate<T: Copy>(
            original: &[(u64, T)],
            target: &mut Vec<(u64, T)>,
            span: &std::ops::Range<u64>,
            start: u64,
        ) {
            for &(at, id) in original {
                if span.contains(&at) {
                    target.push((start + (at - span.start), id));
                }
            }
        }

        enum Part {
            Original(std::ops::Range<usize>),
            Added(Vec<u8>),
        }
        let mut entries = Vec::new();
        let mut size = 4;
        for entry in self.spans(true)? {
            let key = entry.key.as_str();
            if removed.contains(&key) || added.iter().any(|(other, _)| *other == key) {
                continue;
            }
            size += entry.span.len();
            entries.push((java_hash(key), Part::Original(entry.span)));
        }
        for (key, value) in added {
            let mut w = Writer::default();
            w.string(key);
            match value {
                Extra::Text(text) => w.i32(VAL_STRING).string(text),
                Extra::Integer(number) => w.i32(VAL_INTEGER).i32(*number),
                Extra::Long(number) => w.i32(VAL_LONG).i64(*number),
                Extra::Boolean(yes) => w.i32(VAL_BOOLEAN).i32((*yes).into()),
                _ => return Err(ErrorKind::Unsupported.into()),
            };
            size += w.bytes.len();
            entries.push((java_hash(key), Part::Added(w.bytes)));
        }
        entries.sort_by_key(|(hash, ..)| *hash);
        let (mut w, mut local_binders) = (Writer::default(), Vec::new());
        let mut handles = Vec::new();
        w.bytes.reserve_exact(size);
        w.i32(entries.len() as i32);
        for (_, part) in entries {
            match part {
                Part::Added(bytes) => w.bytes.extend(bytes),
                Part::Original(range) => {
                    let start = w.bytes.len() as u64;
                    let span = range.start as u64..range.end as u64;
                    relocate(&self.local_binders, &mut local_binders, &span, start);
                    relocate(&self.handles, &mut handles, &span, start);
                    w.bytes.extend_from_slice(&self.body[range]);
                }
            }
        }
        Ok(Self {
            body: w.bytes.into(),
            local_binders: local_binders.into(),
            handles: handles.into(),
            kept: None,
        })
    }

    /// The String[] under `key`, when the Bundle holds nothing else but,
    /// optionally, the integer `pinned` with that same value.
    pub(crate) fn strings(&self, key: &str, pinned: (&str, i32)) -> io::Result<Vec<String>> {
        let mut body = Reader::new(&self.body);
        let entries = body.i32()?;
        if !(1..=2).contains(&entries) {
            return Err(ErrorKind::Unsupported.into());
        }
        let (mut strings, mut seen) = (None, false);
        for _ in 0..entries {
            let name = body.string()?;
            match body.i32()? {
                VAL_STRINGARRAY if name == key && strings.is_none() => {
                    let count = body.i32()?;
                    if !(0..=MAX_ENTRIES).contains(&count) {
                        return Err(invalid());
                    }
                    let list = (0..count).map(|_| body.string());
                    strings = Some(list.collect::<io::Result<Vec<_>>>()?);
                }
                VAL_INTEGER if name == pinned.0 && !seen && body.i32()? == pinned.1 => seen = true,
                _ => return Err(ErrorKind::Unsupported.into()),
            }
        }
        if !body.is_empty() {
            return Err(invalid());
        }
        strings.ok_or_else(|| ErrorKind::Unsupported.into())
    }

    /// A Bundle with a String[] and an int[], in the order of `ArrayMap`.
    pub(crate) fn answers(strings: (&str, &[String]), numbers: (&str, &[i32])) -> Self {
        let mut entries = [
            (strings.0, VAL_STRINGARRAY, strings.1.len()),
            (numbers.0, VAL_INTARRAY, numbers.1.len()),
        ];
        entries.sort_by_key(|(key, ..)| java_hash(key));
        let mut w = Writer::default();
        w.i32(2);
        for (key, kind, count) in entries {
            w.string(key).i32(kind).i32(count as i32);
            if kind == VAL_STRINGARRAY {
                for string in strings.1 {
                    w.string(string);
                }
            } else {
                for &number in numbers.1 {
                    w.i32(number);
                }
            }
        }
        Self {
            body: w.bytes.into(),
            ..Default::default()
        }
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        let _ = self.write_body(writer);
    }

    /// A nonempty Bundle has object offsets relative to the first byte after MAGIC.
    fn write_body(&self, writer: &mut Writer) -> Option<u64> {
        writer.i32(self.body.len() as i32);
        if self.body.is_empty() {
            return None;
        }
        writer.i32(MAGIC);
        let start = writer.bytes.len() as u64;
        writer.bytes.extend_from_slice(&self.body);
        Some(start)
    }

    pub(crate) fn write_with_objects(
        &self,
        writer: &mut Writer,
        objects: &mut Vec<u64>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        if let Some(start) = self.write_body(writer) {
            let kept = self.kept.iter().flat_map(|kept| kept.offsets.iter());
            let mut passed: Vec<u64> = (self.local_binders.iter())
                .filter(|(_, node)| *node == 0 || allow_node(*node))
                .map(|(rel, _)| rel)
                .chain(kept)
                .map(|rel| start + rel)
                .collect();
            passed.sort_unstable();
            passed.dedup();
            objects.append(&mut passed);
        }
    }
}
