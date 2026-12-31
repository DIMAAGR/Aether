"""Focused physical ownership and call ordering, without real packages or volumes."""
from hashlib import sha256
import re
import unittest

from .allocations import FRESH_COUNTER
from .package_fronts import METHOD
from .selecao import PACKAGE, ROOT, pilot

ANDROID = PACKAGE.parent
CORE = ROOT / "src/core/app/activity"
CONSTANTS = ROOT / "src/core/constants"

# Reconstruct only the reviewed literal moves. The original body fingerprints
# still cover every use site and its surrounding control flow.
LITERAL_MOVES = {
    ("installd", "protocol"): [
        ("storage_paths::CE_ROLLBACK", "misc_ce/0/rollback", 1),
    ],
    ("app_data", "creation"): [
        ("BASE_APK", "base.apk", 1),
        ("storage_paths::REFERENCE_PROFILES", "misc/profiles/ref", 1),
    ],
    ("visual", "selection"): [
        ("MIB", "(1024 * 1024)", 1),
        ("session_files::VOLUME_DIR", "data/volume", 1),
    ],
    ("visual", "recovery"): [("session_files::VOLUME_DIR", "data/volume", 1)],
    ("visual", "reservation"): [
        ("storage_paths::SYSTEM_SETTINGS.as_bytes()", "settings_system.xml", 1),
    ],
    ("package_cache", "product"): [
        ("profile_paths::AOSP_PROFILE", "target/m05-aosp-profile", 1),
        ("session_files::MANIFEST_NAME.as_bytes()", "manifest.txt", 1),
        ("session_files::MANIFEST_NAME", "manifest.txt", 1),
        ("session_files::MANIFEST_PATH", "/manifest.txt", 3),
    ],
    ("package_cache", "code"): [
        ("storage_paths::APP_DIR_PREFIX", "/data/app/", 1),
        ("storage_paths::APK_DATA", "u:object_r:apk_data_file:s0", 1),
        ("BASE_APK.as_bytes()", "base.apk", 2),
    ],
    ("package_cache", "records"): [
        ("storage_paths::PACKAGE_RESERVE.as_bytes()", "/data/system/packages.xml.reservecopy", 1),
        ("storage_paths::RESTRICTIONS_RESERVE.as_bytes()",
         "/data/system/users/0/package-restrictions.xml.reservecopy", 2),
        ("storage_paths::RESTRICTIONS_BACKUP.as_bytes()",
         "/data/system/users/0/package-restrictions-backup.xml", 1),
    ],
}
IMPORTS = {
    "session_files": "session as session_files",
    "profile_paths": "profile as profile_paths",
    "storage_paths": "android::storage as storage_paths",
    "BASE_APK": "android::apk::BASE_APK",
    "MIB": "units::MIB",
}


class PackageAdmission(unittest.TestCase):
    def owner(self, path):
        self.assertTrue(path.is_file(), f"missing {path.name} in {path.parent.name}")
        return path.read_text()

    def method(self, path, name):
        return next(m[2] for m in METHOD.finditer(self.owner(path)) if m[3] == name)

    def before_literal_moves(self, unit, source):
        if unit == ("package_cache", "code"):
            # TIME1 checks the moved conversion. Retain the original digest.
            current = "crate::core::foundation::time::clock_millis("
            self.assertEqual(source.count(current), 2)
            source = source.replace(current, "regime::clock_millis(")
        if unit == ("visual", "selection"):
            # PATHOPEN1 checks the host helper and the single read_bounded call.
            call = "crate::platforms::private_files::open_read_nofollow_nonblock(path)?"
            self.assertEqual(source.count(call), 1)
            source = source.replace(call, """File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?""")
        if unit in (("visual", "provision"), ("visual", "recovery")):
            self.assertEqual(source.count("private_files::open_directory_nofollow("), 1)
            source = source.replace("private_files::open_directory_nofollow(", "package_cache::directory(")
        if unit == ("package_cache", "product"):
            # Inline only the checked path composition for the historic body hash.
            inputs = CORE / "profile_inputs.rs"
            self.assertIn("use crate::core::constants::profile as profile_paths;",
                          self.owner(inputs).splitlines())
            self.assertEqual(self.method(inputs, "image_path").split("{", 1)[1].strip(),
                             "root.join(profile_paths::AOSP_PROFILE).join(name)\n}")
            moved = ("let system =\n            profile_inputs::image_path("
                     "crate::platforms::runtime::root(), profile_inputs::SYSTEM);")
            self.assertEqual(source.count(moved), 1)
            source = source.replace(moved, """let system = crate::platforms::runtime::root()
            .join(profile_paths::AOSP_PROFILE)
            .join(profile_inputs::SYSTEM);""")
            for name in ("SYSTEM", "PINS"):
                self.assertEqual(source.count("profile_inputs::" + name), 1)
                source = source.replace("profile_inputs::" + name, name)
            self.assertEqual(source.count("snapshot::open_session(logs)"), 3)
            self.assertEqual(source.count("private_files::open_directory_nofollow("), 2)
            source = source.replace("snapshot::open_session(logs)", "session(logs)")
            source = source.replace("private_files::open_directory_nofollow(", "directory(")
        if unit == ("package_cache", "records"):
            # Keep both original reads in the historical digest. test_state_reads
            # exercises the current shared body and error order through all callers.
            call = "read_installed_state(volume, owner, "
            for args, old in [
                ("app.package, app.version, app.target", "app"),
                ("\n        volume,\n        owner,\n        app.package(),\n"
                 "        app.version(),\n        app.target_sdk(),\n    ", "app.into()"),
            ]:
                current = (call if old == "app" else "read_installed_state(") + args + ")"
                self.assertEqual(source.count(current), 1)
                source = source.replace(current, call + old + ")")
            shared = next(m[2] for m in METHOD.finditer(source) if m[3] == "read_installed_state")
            signature, body = shared.split(" {\n", 1)
            body = body.removesuffix("\n}").replace(
                "    // Preserve storage errors ahead of an invalid SDK in another package.\n", "")
            statement = "    read_installed_state(volume, owner, package, version, target)"
            self.assertEqual(source.count(statement), 1)
            source = source.replace(statement, body.replace("target.try_into()", "u16::try_from(target)"))
            signature = signature.replace(
                "    package: &str,\n    version: i64,\n    target: impl TryInto<u16>,",
                "    app: PackageIdentity<'_>,")
            body = body.replace("        package,\n        version,\n"
                                "        target.try_into().map_err(|_| io::ErrorKind::InvalidData)?,",
                                "        app.package,\n        app.version,\n        app.target,")
            source = source.replace(shared, signature + " {\n" + body + "\n}")
        if unit == ("app_data", "migration"):
            signature = """    pub(in super::super) fn fixup_app_data(
        &self,
        uuid: &Option<String>,
        flags: i32,
    ) -> Result<(), Failure> {"""
            self.assertEqual(source.count(signature), 1)
            source = source.replace(signature, "    pub(in super::super) fn fixup_app_data("
                                    "&self, uuid: &Option<String>, flags: i32) -> Result<(), Failure> {")
        if unit == ("installd", "protocol"):
            source = self.before_stderr(source)
        if unit == ("app_data", "creation"):
            storage = self.owner(CONSTANTS / "android/storage.rs")
            self.assertIn('pub(crate) const APP_DIR_PREFIX: &str = "/data/app/";', storage.splitlines())
            # R247-IST1 exercises the new parser. Pin its exact replacement
            # here so the move digest still checks everything around it.
            current = """        // A canonical positive session ID has no sign or leading zero.
        let id = name
            .strip_prefix("vmdl")
            .and_then(|s| s.strip_suffix(".tmp"))
            .filter(|s| matches!(s.as_bytes().first(), Some(b'1'..=b'9')))
            .and_then(|s| s.parse::<i32>().ok());
        if id.is_none() || path.strip_prefix(storage_paths::APP_DIR_PREFIX) != Some(name) {"""
            previous = """        let id = name
            .strip_prefix("vmdl")
            .and_then(|s| s.strip_suffix(".tmp"))
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|&id| id > 0);
        if !id.is_some_and(|id| name == format!("vmdl{id}.tmp"))
            || path != format!("/data/app/{name}")
        {"""
            self.assertEqual(source.count(current), 1)
            source = source.replace(current, previous)
            moved = "        use crate::core::constants::android::storage::{APK_DATA as DATA, APK_TEMP as TEMP};"
            self.assertEqual(source.count(moved), 1)
            original = []
            for name, label in (("DATA", "apk_data_file"), ("TEMP", "apk_tmp_file")):
                literal = f'"u:object_r:{label}:s0";'
                self.assertIn(f"pub(crate) const APK_{name}: &str = {literal}", storage.splitlines())
                original.append(f"        const {name}: &str = {literal}")
            source = source.replace(moved, "\n".join(original))
        if unit == ("visual", "reservation"):
            owner = CORE.parent / "apk_input.rs"
            self.assertIn("use crate::platforms::private_files as files;", self.owner(owner).splitlines())
            helper = self.method(owner, "digest_open_apk")
            operation, guard, result, end = helper.split("{\n", 1)[1].splitlines()
            self.assertEqual((result.strip(), end), ("Ok(digest)", "}"))
            moved = "        let digest = digest_open_apk(&file, &before, SOURCE_LIMIT)?;"
            self.assertEqual(source.count(moved), 1)
            operation = operation.replace("    let digest = ", "        let digest =\n            ")
            operation = operation.replace("(file, limit)", "(&file, SOURCE_LIMIT)")
            guard = guard.replace("    files::same_version(before,", "        private_files::same_version(&before,")
            source = source.replace(moved, operation + "\n" + guard)
            storage = self.owner(CONSTANTS / "android/storage.rs")
            self.assertIn("pub(crate) const MAX_SETTINGS_XML: usize = crate::core::constants::units::MIB as usize;",
                          storage.splitlines())
            moved = """    match private_files::read_object(
        user,
        storage_paths::SYSTEM_SETTINGS.as_bytes(),
        storage_paths::MAX_SETTINGS_XML,
    ) {"""
            self.assertEqual(source.count(moved), 1)
            source = source.replace(moved,
                "    match private_files::read_object(user, storage_paths::SYSTEM_SETTINGS.as_bytes(), 1 << 20) {")
        for expression, value, count in LITERAL_MOVES.get(unit, ()):
            symbol = expression.removesuffix(".as_bytes()")
            alias, _, name = symbol.partition("::")
            binding = IMPORTS[alias]
            line = f"use crate::core::constants::{binding};"
            imports = (self.owner(CORE / "profile_inputs.rs")
                       if alias == "profile_paths" and unit == ("package_cache", "product")
                       else source)
            self.assertEqual(imports.splitlines().count(line), 1, unit)
            module = binding.split(" as ")[0] if name else binding.rsplit("::", 1)[0]
            if symbol == "MIB":
                self.assertIn("pub use bytes::MIB;", self.owner(CONSTANTS / "units/mod.rs").splitlines())
                owner = self.owner(CONSTANTS / "units/bytes.rs")
                self.assertIn("pub(crate) const KIB: u64 = 1024;", owner.splitlines())
                self.assertIn("pub const MIB: u64 = 1024 * KIB;", owner.splitlines())
                literal = value
            else:
                owner = self.owner(CONSTANTS / (module.replace("::", "/") + ".rs"))
                self.assertRegex(owner, rf'(?m)^pub\(crate\) const {name or alias}: &str =\s*"{re.escape(value)}";$')
                literal = ('b' if expression.endswith(".as_bytes()") else '') + f'"{value}"'
            # Exclude direct imports from the replacement count.
            if not name:
                source = source.replace(line, "")
            self.assertEqual(source.count(expression), count, (unit, expression))
            source = source.replace(expression, literal)
        if unit == ("package_cache", "product"):
            # test_pin_fields checks the bounded parser against the original grammar.
            parser = """            let mut fields = row.split_ascii_whitespace();
            let [Some(path), Some(digest), Some(name), Some(expected), None] =
                std::array::from_fn(|_| fields.next())
            else {"""
            self.assertEqual(source.count(parser), 1)
            source = source.replace(parser, """            let fields: Vec<_> = row.split_ascii_whitespace().collect();
            let [path, digest, name, expected] = fields[..] else {""")
            # Only this call was wrapped by rustfmt during the move.
            source = source.replace(
                'private_files::publish(\n            &self.snapshot,\n            b"manifest.txt",\n'
                '            &manifest,\n            true,\n        )',
                'private_files::publish(&self.snapshot, b"manifest.txt", &manifest, true)')
        if unit == ("visual", "recovery"):
            root = """    let temporary = temporary_root.is_some();
    let root = match temporary_root {
        Some(root) => std::borrow::Cow::Borrowed(root),
        None => std::borrow::Cow::Owned(workspace()?),
    };"""
            self.assertEqual(source.count(root), 1)
            self.assertEqual(source.count("temporary_root: Option<&Path>"), 1)
            source = source.replace(root, "    let root = workspace()?;")
            source = source.replace("temporary_root: Option<&Path>", "temporary: bool")
            # The runtime pilot executes the shared commit and failure paths.
            # Compare the rest of restoration with its original fingerprint.
            shared = """        Ok(true)
    })();
    finish_runtime(parent, &name, &held.0, result).map(|_| ())"""
            self.assertEqual(source.count(shared), 1)
            source = source.replace(shared, """        private_files::rename(parent, name.as_bytes(), parent, b"runtime", false)
    })();
    if result.is_err() {
        private_files::remove_tree(parent, name.as_bytes(), &held.0)?;
    }
    result?;
    parent.sync_all()""")
        return source

    def before_stderr(self, source):
        # Only the two diagnostics exercised per owner by installd_stderr.
        write = "let _ = writeln!(io::stderr(), "
        self.assertEqual(source.count(write), 2)
        return source.replace(write, "eprintln!(")

    def daemon_history(self, content, tests):
        content = self.before_stderr(content)
        binding = "use crate::core::contracts::install_receipt::receipt;"
        self.assertEqual(content.count(binding), 1)
        contract = CORE.parents[1] / "contracts/install_receipt.rs"
        encoder = self.method(contract, "receipt")
        signature, body = encoder.split(" {\n", 1)
        signature = " ".join(signature.split()).replace("( ", "(").replace(", )", ")")
        content = content.replace(binding, signature + " {\n" + body)
        storage = self.owner(CONSTANTS / "android/storage.rs")
        self.assertIn("pub(crate) const INSTALL_RECEIPT_HEADER_BYTES: usize =\n"
                      "    4 + size_of::<u32>() + size_of::<i32>() + 2 * size_of::<u64>();", storage)
        moved = """    use crate::core::constants::android::storage::INSTALL_RECEIPT_HEADER_BYTES;
    let mut record = Vec::with_capacity(INSTALL_RECEIPT_HEADER_BYTES + package.len());"""
        self.assertEqual(content.count(moved), 1)
        content = content.replace(moved, """    const HEADER: usize = 4 + 4 + 4 + 8 + 8;
    let mut record = Vec::with_capacity(HEADER + package.len());""")
        # cf1171a4 added this boundary test. Verify it separately before
        # comparing the remaining test module to the d2642f2a fingerprint.
        case, = [m for m in METHOD.finditer(tests)
                 if m[3] == "data_request_checks_uid_boundaries_and_target_sdk"]
        self.assertEqual(sha256(case[2].encode()).hexdigest(),
                         "718225d0814d751edc8a510580d1fb1e8e762bd2f31a91bb7ea1001ab0a7efc8")
        addition = '    #[cfg(feature = "keystore")]\n    #[test]\n' + case[0] + "\n\n"
        self.assertEqual(tests.count(addition), 1)
        identity = self.owner(CONSTANTS / "android/identity.rs")
        for binding in ("{APPLICATION_UIDS, SHELL_UID}", "{ROOT_UID as AID_ROOT, SYSTEM_UID as AID_SYSTEM}"):
            self.assertIn(f"use crate::core::constants::android::identity::{binding};", content.splitlines())
        for declaration in ("SYSTEM_UID: u32 = 1000;", "SHELL_UID: u32 = 2000;",
                            "FIRST_APPLICATION_UID: u32 = 10_000;",
                            "LAST_APPLICATION_UID: u32 = 19_999;",
                            "APPLICATION_UIDS: std::ops::RangeInclusive<u32> =\n"
                            "    FIRST_APPLICATION_UID..=LAST_APPLICATION_UID;"):
            self.assertIn("pub(crate) const " + declaration, identity)
        current = "target_sdk > 0 && (matches!(uid, AID_SYSTEM | SHELL_UID) || APPLICATION_UIDS.contains(&uid))"
        self.assertEqual(content.count(current), 1)
        original = "target_sdk > 0 && matches!(uid, 1000 | 2000 | 10000..=19999)"
        return content.replace(current, original), tests.replace(addition, "")

    def before_reopen(self, endpoint):
        # The registration vector is checked independently by test_receipt_layout.
        frame = """        let frame = crate::core::contracts::install_receipt::registration(meta.dev(), meta.ino());
        stream.write_all(&frame)?;"""
        self.assertEqual(endpoint.count(frame), 1)
        endpoint = endpoint.replace(frame, """        stream.write_all(b"ICE1")?;
        stream.write_all(&meta.dev().to_le_bytes())?;
        stream.write_all(&meta.ino().to_le_bytes())?;""")
        # 48a2c7d1 relies on DIRECTORIES having just been checked by reopen.
        # Require adjacency. No intervening operation may invalidate the proof.
        branches = """    let (data, prepared) = if reopen {
        let data = layout::reopen(storage)?;
        let prepared = layout::reopened_ce(&data)?;
        (data, prepared)
    } else {
        let data = layout::prepare(storage)?;
        let prepared = layout::prepared_ce(&data)?;
        (data, prepared)
    };"""
        self.assertEqual(endpoint.count(branches), 1)
        return endpoint.replace(branches, """    let data = if reopen {
        layout::reopen(storage)?
    } else {
        layout::prepare(storage)?
    };
    let prepared = layout::prepared_ce(&data)?;""")

    def cache_history(self, content, tests):
        # Preserve the original 41-body digest across PATHOPEN2, CIROOT1 and PC1.
        route = "private_files::open_directory_nofollow("
        self.assertEqual((content.count(route), tests.count(route)), (0, 9))
        tests = tests.replace(route, "directory(").replace(
            "DirBuilderExt, OpenOptionsExt, PermissionsExt", "DirBuilderExt, PermissionsExt")
        host = ROOT / "src/platforms/macos/private_files/path.rs"
        opening = self.method(host, "open_directory_nofollow").replace(
            "fn open_directory_nofollow(path: impl AsRef<std::path::Path>)", "fn directory(path: &Path)"
        ).replace("    use std::os::unix::fs::OpenOptionsExt;\n\n", "")
        snapshot = CORE / "snapshot.rs"
        root = self.method(snapshot, "open_session")
        child = self.method(snapshot, "open_session_at")
        self.assertEqual(root.splitlines()[1].strip(), "open_session_at(&" + route + "logs)?)")
        session = child.replace("fn open_session_at(parent: &File)", "fn session(logs: &Path)").replace(
            'open_directory(parent, b"session")', 'open_directory(&directory(logs)?, b"session")')
        current = "        if !private_files::is_private_directory(&child.metadata()?) {"
        self.assertEqual(content.count(current), 1)
        content = content.replace(current, """        let m = child.metadata()?;
        // SAFETY: geteuid takes no arguments and transfers no ownership.
        if m.mode() & 0o7777 != 0o700 || m.uid() != unsafe { libc::geteuid() } {""")
        return "\n".join((content, opening, session)), tests

    def split(self, root, owners, count, digest, tail_hash, block=None, revised=(), relocated=()):
        self.assertFalse(root.with_suffix(".rs").exists())
        front = self.owner(root / "mod.rs")
        marker = "#[test]\nfn aliases_are" if root.name == "visual" else "#[cfg(test)]\nmod tests {"
        content, sep, tests = front.partition(marker)
        self.assertTrue(sep)
        if root.name == "package_cache":
            content, tests = self.cache_history(content, tests)
        if root.name == "installd":
            content, tests = self.daemon_history(content, tests)
        if root.name == "app_data":
            # Undo only the focused namespace introduced in 372f016a.
            # The original fingerprint still covers all six bodies and their order.
            header = "    mod reconstrucao {\n        use super::*;\n\n"
            self.assertEqual(tests.count(header), 1)
            before, group = tests.split(header)
            cases, closing, after = group.partition("\n    }\n")
            self.assertTrue(closing)
            self.assertEqual(cases.count("        #[test]\n"), 6)
            self.assertTrue(all(not line or line.startswith("    ") for line in cases.splitlines()))
            tests = before + "\n".join(line[4:] for line in cases.split("\n")) + "\n" + after
        self.assertEqual(sha256((sep + tests).encode()).hexdigest(), tail_hash)
        if block:
            start, length, expected = block
            body = content.encode()
            offset = body.index(start)
            self.assertEqual(sha256(body[offset:offset + length]).hexdigest(), expected)
        units = [content]
        for name, expected in owners.items():
            self.assertIn(f"mod {name};", content)
            child = self.owner(root / f"{name}.rs")
            if root.name == "installd" and name == "endpoint":
                child = self.before_reopen(child)
            methods = {m[3] for m in METHOD.finditer(child)}
            self.assertTrue(set(expected) <= methods, (name, methods))
            units.append(self.before_literal_moves((root.name, name), child))
        # The digest covers the bodies that are still those of the move in
        # d2642f2a. A revised one is named here and has a case of its own.
        methods = [m for text in units for m in METHOD.finditer(text)]
        # Keep relocated bodies in the original digest and reject local copies.
        for path, names in relocated:
            self.assertTrue(set(names).isdisjoint(m[3] for m in methods))
            moved = [m for m in METHOD.finditer(self.owner(path)) if m[3] in names]
            self.assertCountEqual([m[3] for m in moved], names)
            methods.extend(moved)
        self.assertEqual({m[3] for m in methods} & set(revised), set(revised))
        bodies = sorted(m[2] for m in methods if m[3] not in revised)
        self.assertEqual(len(bodies), count)
        self.assertEqual(sha256("\0".join(bodies).encode()).hexdigest(), digest)
        return content

    def test_catalog(self):
        identity = ROOT / "src/shared/algorithms/digest.rs"
        digest = self.owner(ANDROID / "admission/digest.rs")
        self.assertIn("pub(crate) use crate::shared::algorithms::digest::{hex, hex_text};", digest)
        front = self.split(ANDROID / "admission", {
            "digest": ("file", "split_file", "set_digest", "split_name", "short_component", "java_name"),
            "registry": ("registry", "decimal", "row", "parse"),
        }, 38, "04b44bccfebece88a8a06976869709a21e781cee95f690326f6d8f8efac96263",
           "b2cb0f2aa7816666cd3566bfc0b4393966ef33feafaac1a8abd63c72cd3fed26",
           revised=("registered_launch",), relocated=((identity, ("hex", "hex_text")),))
        for name in ["signed.lock", "verified.lock"]:
            self.assertIn(f'include_str!("../../../../tests/fixtures/visual-probes/{name}")', front)
        self.assertIn('include_str!("../admitted-apps.lock")', front)
        self.assertEqual(front.count("static SESSION:"), 1)

    def test_digest(self):
        method = self.method(ANDROID / "admission/digest.rs", "set_digest")
        pilot(method + r'''
mod shared {pub mod algorithms {pub mod digest {
    pub fn sha256_hex(b:&[u8])->String {String::from_utf8(b.to_vec()).unwrap()}
}}}
fn main(){
    assert_eq!(set_digest("base",[]),"base");
    let a=("split.a","a");let b=("split.b","b");
    assert_eq!(set_digest("base",[a,b]),"base\na split.a\nb split.b\n");
    assert_eq!(set_digest("base",[b,a]),"base\nb split.b\na split.a\n");
}''')

    def test_data(self):
        self.split(ANDROID / "installd/app_data", {
            "paths": ("valid_package", "check_user", "uid", "sandbox_paths", "subdirectories"),
            "creation": ("installed_inodes", "create_locked", "prepare_profiles", "remove_stage", "destroy"),
            "migration": ("migrate", "cleanup_invalid_package_dirs", "fixup_group"),
        }, 31, "b00a4291fe221d3da890eec25008b72f8758b49e20d3afcf2cdbd2571a0d39fc",
           "e1f6cfe3e8456e0bc28b26abcfb1b36b6de88a1acf52688ab65df0052d417c58",
           revised=("cleanup_invalid_package_dirs", "create_locked", "migrate_app_data", "migrate"))

    def test_migration(self):
        migrate = self.method(ANDROID / "installd/app_data/migration.rs", "migrate")
        pilot(r'''
use std::{io,cell::RefCell};
const SETATTR:u32=1; const MOVE:u32=2;const REMOVE_NAME:u32=3;const ADD_NAME:u32=4;
const RMDIR:u32=7;
const DEFAULT_STORAGE:u32=0;
thread_local!{static STEPS:RefCell<Vec<u32>>=RefCell::new(vec![]);}
thread_local!{static READS:RefCell<[u32;5]>=RefCell::new([0;5]);}
fn read(i:usize){READS.with_borrow_mut(|r|r[i]+=1);}
fn step(i:u32){STEPS.with_borrow_mut(|s|s.push(i));}
struct Dir(bool);
struct Identity{label:String}
fn open_optional(d:&Dir,n:&str)->io::Result<Option<Dir>>{d.open(n).map(Some)}
impl Dir{
    fn walk(&self,s:&str)->io::Result<Self>{read(0);Ok(Dir(s=="ce"))}
    fn open(&self,n:&str)->io::Result<Self>{read(1);assert_eq!(n,"a.b");Ok(Dir(self.0))}
    fn has_mark(&self,_:u32)->io::Result<bool>{read(2);Ok(self.0)}
    fn identity(&self)->io::Result<Identity>{read(3);Ok(Identity{label:String::new()})}
    fn mark(&self,_:u32)->io::Result<()>{panic!("already marked")}
    fn verify_same(&self,held:&Dir)->io::Result<()>{assert_eq!(self.0,held.0);Ok(())}
    fn verify_identity(&self,_:&Identity)->io::Result<()>{read(4);Ok(())}
    fn remove_pinned(&self,n:&str,child:&Dir)->io::Result<()>{
        assert_eq!(n,"a.b");assert!(!self.0&&!child.0);step(5);Ok(())
    }
    fn hand_over(&self,n:&str,to:&Dir,held:&Dir)->io::Result<()>{
        assert_eq!(n,"a.b");assert!(self.0&&held.0&&!to.0);step(6);Err(io::ErrorKind::Interrupted.into())
    }
}
struct App{data:Dir,deny:u32}
impl App{
    fn require(&self,_:&str,p:u32)->io::Result<()>{
        step(p);if STEPS.with_borrow(|s|s.len() as u32)==self.deny{
            Err(io::ErrorKind::PermissionDenied.into())
        }else{Ok(())}
    }
''' + migrate + r'''
}
fn main(){
    let order=[MOVE,REMOVE_NAME,ADD_NAME,REMOVE_NAME,RMDIR,5,6];
    for deny in 0..=5 {
        let (expected,steps)=if deny==0 {(io::ErrorKind::Interrupted,&order[..])}
            else {(io::ErrorKind::PermissionDenied,&order[..deny as usize])};
        let app=App{data:Dir(false),deny};
        app.migrate("a.b","ce","de",false).unwrap();
        // Direct calls in migrate, excluding storage internals and policy.
        assert_eq!(READS.take(),[1,1,1,0,0]);
        assert_eq!(app.migrate("a.b","ce","de",true).unwrap_err().kind(),expected);
        assert_eq!(STEPS.take(),steps);
        let reads=READS.take();
        if deny==0 {assert_eq!(reads,[6,3,5,4,7]);}
    }
}''')

    def test_daemon(self):
        self.split(ANDROID / "installd", {
            "contexts": ("session_contexts", "verify_contexts", "prepare_empty"),
            "protocol": ("exception", "write", "transaction", "dispatch", "create_args", "write_created"),
            "endpoint": ("event_source", "serve", "serve_with_receipt", "observe"),
        }, 21, "823feb9672a1635b5b984398bca6bfdcf3534302ec6c9b8437926e598901fd8d",
           "0b5024d6478b3d854726012c8c85b04cb328e06949e6dfd0d0e3a6fd4614a54b",
           (b'#[cfg(all(test, feature = "keystore"))]',1614,
            "c8ac604964ba5bb4f2d21d3999b19c404d98044c96b6ba9c092e9d441a2a9e98"),
           revised=("answer",))

    def test_receipt(self):
        self.owner(ANDROID / "installd/protocol.rs")
        from .installd import protocol
        protocol(r'''
fn main(){
    let mut w=request();w.i32(2);item(&mut w,&args("dev.fixture"),false);item(&mut w,&args("bad"),false);
    let (mut peer,stream)=UnixStream::pair().unwrap();
    let mut proof=Some(("bad".to_owned(),stream));
    let call=Call{code:transaction("createAppDataBatched"),uid:AID_SYSTEM,parcel:&w.bytes,objects:&[]};
    let reply=answer(&mut proof,&data(),&call);
    assert_eq!(Reader::new(&reply).i32().unwrap(),0);
    assert_eq!(EFFECTS.load(Relaxed),2);assert!(proof.is_none());
    let mut bytes=vec![];peer.read_to_end(&mut bytes).unwrap();assert!(bytes.is_empty());
}
''')

    def test_cache(self):
        front = self.split(CORE / "package_cache", {
            "product": ("bind", "check", "decide", "prepare", "publish"),
            "code": ("stage_code", "stage_update", "write_code", "clear_code_cache"),
            "records": ("commit_update", "publish_checked", "read_installed_state", "commit_component_use"),
            "recovery": ("cold_recovery_needed", "recovery_launch_state", "framework_status"),
        }, 41, "ade348189bb59be4f448d4eb58a507932ef97ae7089864ad320339e51291b09d",
           "48d93e1d1475d6337e945c14c65ea8f966e44c38a8b82616bda5d557bf4e86b3",
           (b"#[cfg(test)]\npub(super) fn publish_initial",238,
            "e3e188a5a7313215b87ad83ed4af38aee25b7ba9de18c455cd94482252b5621c"),
           revised=("blob", "framework_status", "image", "store", "blob_parts", "stored_blob"),
           relocated=((CORE / "profile_inputs.rs",
                       ("image", "store", "blob", "blob_parts", "stored_blob")),))
        inputs = self.owner(CORE / "profile_inputs.rs")
        self.assertNotIn("package_cache.lock", front)
        # These two helpers postdate the 41 original bodies. Pin both here.
        for name, expected in (
            ("blob_parts", "accb28597b9f63964aaac7368c43574ef5550c70c82efdf9a0e0554918918846"),
            ("stored_blob", "05ee86b96dc6925abec5bb47e2e56def4a9264331f7ae037ca1299df575c6da3"),
        ):
            body, = (m[2] for m in METHOD.finditer(inputs) if m[3] == name)
            self.assertEqual(sha256(body.encode()).hexdigest(), expected, name)
        self.assertIn('include_str!("package_cache.lock")', inputs)

    def test_state_reads(self):
        owner = CORE / "package_cache/records.rs"
        readers = "\n".join(self.method(owner, name) for name in (
            "read_installed_state", "installed_state", "state_of_another", "check_pending_state"))
        pilot(r"""
use std::{cell::Cell, io::{self, ErrorKind::*}};
const PACKAGES: &[u8] = b"p";
const RESTRICTIONS: &[u8] = b"r";
struct File { step: Cell<u8>, fail: u8 }
fn verified_store(f:&File, owner:[u8;16]) -> io::Result<&File> {
    assert_eq!(owner, [3;16]);
    assert_eq!(f.step.replace(1), 0);
    if f.fail == 1 { return Err(PermissionDenied.into()); }
    Ok(f)
}
impl File {
    fn read(&self, path:&[u8]) -> io::Result<Vec<u8>> {
        let step=self.step.get()+1;
        self.step.set(step);
        assert_eq!(path, [PACKAGES,RESTRICTIONS][usize::from(step-2)]);
        if step==self.fail { return Err(if step==2 {NotFound} else {Interrupted}.into()); }
        Ok(path.to_vec())
    }
}
mod settings {
    pub type LaunchState = u16;
    pub fn package_state(p:&[u8],r:&[u8],name:&str,v:i64,sdk:u16)->std::io::Result<u16> {
        assert_eq!((p,r,name,v),(super::PACKAGES,super::RESTRICTIONS,"a.b",42));
        Ok(sdk)
    }
}
struct AdmittedApp;
impl AdmittedApp {
    fn package(&self)->&'static str {"a.b"}
    fn version(&self)->i64 {42}
    fn target_sdk(&self)->u16 {35}
}
#[derive(Clone, Copy)]
struct PackageIdentity<'a>{package:&'a str,version:i64,target:u16}
impl From<AdmittedApp> for PackageIdentity<'_> {
    fn from(_:AdmittedApp)->Self {panic!("unneeded full installation identity")}
}
struct StoppedInstallation { state:u16, code:u16 }
fn verify_stopped_installation(f:&File,app:PackageIdentity,state:&u16)->io::Result<u16>{
    assert_eq!(f.step.replace(4),3);
    assert_eq!(*state,app.target);
    Ok(7)
}
""" + readers + r"""
fn main() {
    let file=|fail| File{fail,step:Cell::new(0)};
    for (fail,expected) in [(1,PermissionDenied),(2,NotFound),(3,Interrupted),(0,InvalidData)] {
        for target in [-1,65536] {
            assert_eq!(state_of_another(&file(fail),[3;16],"a.b",42,target).unwrap_err().kind(),expected);
        }
    }
    for target in [0,35,65535] {
        assert_eq!(state_of_another(&file(0),[3;16],"a.b",42,target).unwrap(),target as u16);
    }
    let id=PackageIdentity{package:"a.b",version:42,target:34};
    let stopped=check_pending_state(&file(0),[3;16],id).unwrap();
    assert_eq!((stopped.state,stopped.code),(34,7));
    assert_eq!(installed_state(&file(0),[3;16],AdmittedApp).unwrap(),35);
}
""")

    def test_pin_fields(self):
        bind = self.method(CORE / "package_cache/product.rs", "bind")
        start = bind.index("            let ", bind.index("for row in pins.lines() {"))
        parse = bind[start:bind.index("            let guest =", start)]
        pins = CORE / "package_cache.lock"
        pilot(FRESH_COUNTER + f'\nconst PINS: &str = include_str!("{pins}");\n' + r"""
const INVALID: std::io::ErrorKind = std::io::ErrorKind::InvalidData;
fn fields(row: &str) -> std::io::Result<[&str; 4]> {
""" + parse + r"""
    Ok([path, digest, name, expected])
}
fn main() {
    assert_eq!(fields(" a\tb  c d\r").unwrap(), ["a","b","c","d"]);
    for bad in ["", " ", "a", "a b", "a b c", "a b c d e", "a b c d e f", "a\u{a0}b c d"] {
        assert_eq!(fields(bad).unwrap_err().kind(), INVALID);
    }
    assert!(!PINS.is_empty());
    for row in PINS.lines() {
        let reference: Vec<_> = row.split_ascii_whitespace().collect();
        assert_eq!(fields(row).unwrap().as_slice(), reference.as_slice());
    }
    FRESH.store(0, Relaxed);
    for row in PINS.lines() {
        std::hint::black_box(fields(std::hint::black_box(row)).unwrap());
    }
    let count = FRESH.load(Relaxed);
    println!("pin rows={} allocations={count}", PINS.lines().count());
    assert_eq!(count, 0);
}
""")

    def test_package_replica_paths(self):
        storage = self.owner(CONSTANTS / "android/storage.rs")
        cache = self.owner(CORE / "package_cache/mod.rs")
        linux = self.owner(ROOT / "src/subsystems/linux/descriptors/protected.rs")
        names = ("PACKAGE_PRIMARY", "PACKAGE_BACKUP", "PACKAGE_RESERVE",
                 "RESTRICTIONS_PRIMARY", "RESTRICTIONS_BACKUP", "RESTRICTIONS_RESERVE")
        declarations = []
        for name in names:
            start = storage.index("pub(crate) const " + name + ":")
            self.assertFalse(storage[:start].rstrip().endswith('#[cfg(feature = "keystore")]'))
            declarations.append(storage[start:storage.index(";", start) + 1])
        replicas = cache[cache.index("const PACKAGES:"):cache.index("fn open_store(")]
        records = linux[linux.index("struct Record {"):linux.index("];", linux.index("const RECORDS:")) + 2]
        for source in (replicas, records):
            for name in names:
                self.assertEqual(source.count("storage_paths::" + name + ".as_bytes()"), 1)
        pilot("mod storage_paths {\n" + "\n".join(declarations) + "\n}\n" + replicas + records + r"""
fn main() {
    let expected = [
        ("/data/system/packages.xml", "/data/system/packages-backup.xml"),
        ("/data/system/users/0/package-restrictions.xml", "/data/system/users/0/package-restrictions-backup.xml"),
    ];
    for (i, (primary, backup)) in expected.into_iter().enumerate() {
        let record = &RECORDS[i + 2];
        let (path, reserve, old) = PACKAGE_REPLICAS[i];
        assert_eq!(path, primary.as_bytes());
        assert_eq!(old, backup.as_bytes());
        assert_eq!(reserve, format!("{primary}.reservecopy").as_bytes());
        assert_eq!((record.primary, record.reserve, record.backup), (path, reserve, old));
        assert_eq!(record.mode, 0o660);
    }
}
""")

    def test_backup(self):
        check = self.method(CORE / "package_cache/recovery.rs","cold_recovery_needed")
        pilot(r'''
use std::{io,cell::Cell};
const PACKAGE_REPLICAS:[(u8,u8,u8);2]=[(1,2,3),(4,5,6)];
struct IntegrityEnvironment{bad:u8,asked:Cell<bool>}
impl IntegrityEnvironment{
    fn check_replicas(&self,a:u8,b:u8,c:u8,m:u32)->io::Result<()>{
        assert_eq!((b,c,m),(a+1,a+2,0o660));
        if a==self.bad{Err(io::ErrorKind::InvalidData.into())}else{Ok(())}
    }
    fn has_only_backup(&self,a:u8,b:u8,c:u8,m:u32)->bool{
        assert_eq!((a,b,c,m),(4,5,6,0o660));self.asked.set(true);true
    }
}
''' + check + r'''
fn main(){
    for (bad,enabled,expected) in [(0,true,Some(false)),(1,true,None),(4,false,None),(4,true,Some(true))]{
        let store=IntegrityEnvironment{bad,asked:Cell::new(false)};
        assert_eq!(cold_recovery_needed(&store,enabled).ok(),expected);
        assert_eq!(store.asked.get(),expected==Some(true));
    }
}''')

    def test_visual(self):
        # Keep separate fingerprints for the unchanged 104a819c bodies,
        # the six digest/trace/name revisions and the DIR3 migration.
        prior = {
            "selection": ("admitted",),
            "reservation": ("open_with_preverified",),
            "launch": ("authorize", "review"),
            "recovery": ("create", "stage"),
        }
        names = tuple(name for group in prior.values() for name in group)
        bodies = []
        for unit, group in prior.items():
            for name in group:
                body = self.method(CORE / f"visual/{unit}.rs", name)
                if name == "create":
                    self.assertEqual(body.count("private_files::open_directory_nofollow(&root)"), 1)
                    body = body.replace("private_files::open_directory_nofollow(&root)", "package_cache::directory(&root)")
                    self.assertEqual(body.count("opening, Some(&root), &dir"), 1)
                    body = body.replace("opening, Some(&root), &dir", "opening, true, &dir")
                bodies.append(body)
        bodies.sort()
        self.assertEqual(sha256("\0".join(bodies).encode()).hexdigest(),
                         "8d20494351ba1754df4a34ad3ba4fb93c2eb9b7ea956e1b25bfb1e878b0281b9")
        runtime = self.method(CORE / "visual/recovery.rs", "prepare_runtime")
        self.assertEqual(runtime.count("opening, None, &dir"), 1)
        runtime = runtime.replace("opening, None, &dir", "opening, false, &dir")
        shared = """        Ok(true)
    })();
    finish_runtime(parent, &name, pinned, result)"""
        self.assertEqual(runtime.count(shared), 1)
        runtime = runtime.replace(shared, """        private_files::rename(parent, name.as_bytes(), parent, b"runtime", false)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        private_files::remove_tree(parent, name.as_bytes(), pinned)?;
    } else {
        parent.sync_all()?;
    }
    result""")
        self.assertEqual(sha256(runtime.encode()).hexdigest(),
                         "2f3a38bb7fa72c628186d5b55dc45364672d67e2a72292dd8fe29f510443da58")
        front = self.split(CORE / "visual", {
            "selection": ("named", "selection_with_data", "read_bounded", "admitted", "installation_of"),
            "reservation": ("reserve", "resolve_locked", "resolve_locked_with_preverified", "open_with_preverified"),
            "launch": ("launch_request", "subject", "authorize", "profile_request", "launch_installed"),
            "control": ("open_or_show", "stop", "wait_closed"),
            "provision": ("prepare_stopped", "with_code", "provision_native", "with_product"),
            "recovery": ("create", "restore_runtime", "prepare_runtime", "create_admitted"),
        }, 36, "14e769fa5e098628fb5143493d244cf1681d74399463ca7981c875b948219e36",
           "d8e323b5aec379f4ab35ba428c6c78d9c65decd868061eb8b4e001879eaea3d4",
           (b"#[test]\nfn installation_requires",1050,
            "ecdf376e992d896316bbd4df9e921efe77c36a0af3051899cb24d1fefbe84f28"),
            revised=(
                "end_background", "hold", "launch", "launch_installed", "launch_request",
                "open", "open_or_show", "reserve", "reserved", "resolve_visual",
                "selection_with_data", "stop", "subject", "wait_closed",
                "prepare_runtime", "finish_runtime", *names))
        self.assertIn("mod container;",front)

    def test_show(self):
        show = self.method(CORE / "visual/control.rs","open_or_show")
        pilot(r'''
use std::{io,time::Duration,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
type Regime=(); type LaunchLogs=();
#[derive(Clone,Copy)] enum Environment{Installed}
impl Environment{fn mode(self,_:bool){}}
enum Window{Interactive(u16)}
enum Request{Show}
fn launch_request(_: &str,_:Option<(u8,())>,_:Environment,_:(),_:Window,_:(),_:())->io::Result<bool>{
    COUNT.fetch_add(1,Relaxed);Ok(false)
}
static COUNT:AtomicUsize=AtomicUsize::new(0);
fn selection_with_data(_: &str)->io::Result<Option<(u8,())>>{Ok(Some((1,())))}
fn installed(_:u8)->io::Result<u8>{Ok(2)}
mod private_files {pub fn open_directory_nofollow(p:&u8)->std::io::Result<u8>{Ok(*p)}}
mod session_control{use super::*;pub fn ask(_: &u8,_:Request)->io::Result<bool>{Ok(true)}}
fn end_background(_: &u8)->io::Result<bool>{panic!()}
fn launch_in(_: &str,_:Environment,_:bool,_:u16,_:(),_:())->io::Result<bool>{
    COUNT.fetch_add(1,Relaxed);Ok(false)
}
mod control {use super::*;
''' + show + r'''
pub fn run(){assert!(open_or_show("dev.fixture",1,(),()).unwrap());}
}
fn main(){control::run();assert_eq!(COUNT.load(Relaxed),0);}
''')
