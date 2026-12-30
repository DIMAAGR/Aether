//! Android 15 r1 PackageItemInfo → ApplicationInfo → ComponentInfo → ActivityInfo.
//! Only an admitted single-APK app at its admitted version. Reject unknown optional payloads
//! rather than recovering offsets from strings within an untrusted parcel.
use super::*;
use crate::core::constants::android::probe as probe_ids;

struct Info<'a>(Reader<'a>);

impl<'a> Info<'a> {
    fn int(&mut self) -> io::Result<i32> {
        self.0.i32()
    }
    fn expect(&mut self, n: i32) -> io::Result<()> {
        if self.int()? != n {
            return Err(BAD.into());
        }
        Ok(())
    }
    fn words(&mut self, count: usize) -> io::Result<()> {
        self.0.take(count * 4).map(drop)
    }
    fn string(&mut self) -> io::Result<Option<&'a [u8]>> {
        let n = self.int()?;
        if n == -1 {
            return Ok(None);
        }
        let n = usize::try_from(n).map_err(|_| BAD)?;
        let bytes = self.0.take(n + 1)?;
        if bytes[n] != 0 || bytes[..n].contains(&0) {
            return Err(BAD.into());
        }
        Ok(Some(&bytes[..n]))
    }
    fn strings(&mut self, n: usize) -> io::Result<()> {
        for _ in 0..n {
            self.string()?;
        }
        Ok(())
    }
    fn array(&mut self) -> io::Result<()> {
        match self.int()? {
            -1 => Ok(()),
            n @ 0..=256 => self.strings(n as usize),
            _ => Err(BAD.into()),
        }
    }
    fn empty(&mut self) -> io::Result<()> {
        match self.int()? {
            -1 | 0 => Ok(()),
            _ => Err(BAD.into()),
        }
    }
    fn item(&mut self, pkg: &str, class: Option<&str>) -> io::Result<()> {
        let name = self.string()?;
        if class.is_some_and(|value| name != Some(value.as_bytes()))
            || self.string()? != Some(pkg.as_bytes())
        {
            return Err(DENIED.into());
        }
        self.int()?; // label resource
        self.expect(1)?; // TextUtils plain CharSequence
        self.string()?;
        self.words(2)?; // icon, logo
        self.expect(-1)?; // no metadata Bundle
        self.words(2)?; // banner, showUserIcon
        self.expect(0) // not archived
    }
    fn application(&mut self, pkg: &str, version: i64) -> io::Result<()> {
        self.expect(0)?; // unsquashed object
        self.item(pkg, None)?;
        self.strings(4)?; // affinity, permission, process, class
        self.words(7)?; // theme, flags, private flags, widths
        match self.int()? {
            0 => (),
            1 => self.words(4)?,
            _ => return Err(BAD.into()),
        }
        self.strings(4)?; // scan and source paths
        for _ in 0..4 {
            self.empty()?;
        } // no splits or sparse dependencies
        self.strings(3)?; // native library paths
        self.int()?;
        self.strings(2)?; // CPU ABIs
        self.array()?;
        self.array()?; // resources and overlays
        self.strings(2)?; // seInfo
        self.array()?; // shared library files
        self.empty()?;
        self.empty()?; // no shared library records
        self.strings(3)?; // storage paths
        if self.int()? != probe_ids::APP_UID as i32 {
            return Err(DENIED.into());
        }
        self.words(2)?; // min, target SDK
        if self.0.i64()? != version || self.int()? != 1 {
            return Err(DENIED.into()); // another version, or disabled
        }
        self.words(2)?; // enabled setting, location
        self.strings(2)?; // manageSpaceActivityName, backup agent
        self.words(8)?; // description through target sandbox
        self.string()?;
        self.empty()?; // class loader, split loaders
        self.int()?; // compile SDK
        self.strings(2)?; // codename, factory
        self.words(4)?; // icons, hidden API policy, hidden until installed
        self.string()?; // zygote preload
        self.words(3)?; // allocator modes
        if !matches!(self.int()?, -1..=1) {
            return Err(BAD.into());
        }
        self.0.i64()?; // creation timestamp
        self.expect(0)?; // no per-process class names
        self.words(2)?; // locale and switching
        self.empty() // embedding certificates
    }
    fn activity(&mut self, pkg: &str, version: i64, class: &str) -> io::Result<()> {
        self.item(pkg, Some(class))?;
        self.application(pkg, version)?;
        self.strings(2)?; // process and split
        self.array()?; // attribution tags
        self.int()?;
        if self.int()? != 1 || self.int()? != 1 || self.int()? != 0 {
            return Err(DENIED.into());
        }
        self.words(3)?; // theme and launch modes
        self.strings(2)?; // permission, affinity
        // An activity-alias names the Activity it opens. ActivityStarter
        // resolves it again, in the same package by the manifest's rules.
        if let Some(target) = self.string()?
            && !std::str::from_utf8(target).is_ok_and(crate::android::admission::class_name)
        {
            return Err(DENIED.into());
        }
        self.string()?; // launch token
        self.words(6)?; // flags through UI options
        self.string()?; // parent
        self.words(3)?; // persistence, recents, lock task mode
        self.expect(0)?; // no window layout
        self.int()?;
        self.string()?; // VR component
        self.words(5)?; // rotation, color, aspect ratios, size changes
        self.empty()?;
        self.string()?; // display category
        self.int()?;
        if !self.0.is_empty() {
            return Err(BAD.into());
        }
        Ok(())
    }
}

pub(super) fn check(bytes: &[u8], pkg: &str, version: i64, class: &str) -> io::Result<()> {
    let mut info = Info(Reader::new(bytes));
    info.expect(0)?; // readException
    info.expect(1)?; // non-null typed result
    info.activity(pkg, version, class).inspect_err(|_| {
        let _ = writeln!(
            io::stderr(),
            "ActivityInfo rejected at byte {}",
            info.0.position()
        );
    })
}
