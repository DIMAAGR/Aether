"""AET-247. Count fresh allocations in the production receipt codec only."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot
from .shared_hex import hex_module


HARNESS = r'''
use std::io;
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
mod profile_inputs {
    pub const SYSTEM:&str="system";
    pub const PRODUCT:&str="product";
}
#[derive(Clone,Copy)]
enum Scheme { V2, V3 }
impl std::fmt::Display for Scheme {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.write_str(match self { Self::V2=>"v2", Self::V3=>"v3" })
    }
}
#[derive(Clone,Copy)]
enum SettingsOrigin { Legacy, NativeFreshR1(Scheme) }
struct PendingApp {package:String,version:i64,target_sdk:i32,digest:String,launcher:String}
// Only the codec is measured. Native tests exercise application policy.
impl PendingApp { fn check(&self)->io::Result<()> {Ok(())} }
struct InstallationIdentity {
    app:PendingApp, signer:String, owner:[u8;16], volume_inode:u64, settings:SettingsOrigin
}
use identity::hex as hex_digest;
impl InstallationIdentity {
'''

CASES = r'''
}
fn main() {
    let mut counts = Vec::new();
    for (tag,tail) in [("AETP1",""),("AETP2"," 10009 v2 native-fresh-r1"),
                      ("AETP2"," 10009 v3 native-fresh-r1")] {
        let row = format!("{tag} {:032x} 42 {} {} org.test 1 35 org.test.Main system product{tail}\n",
                          3u128,"a".repeat(64),"b".repeat(64));
        FRESH.store(0, Relaxed);
        let id = InstallationIdentity::parse(row.as_bytes()).unwrap();
        let reads = FRESH.load(Relaxed);
        FRESH.store(0, Relaxed);
        let canonical = id.record();
        let writes = FRESH.load(Relaxed);
        assert_eq!(canonical,row);
        counts.push((reads,writes));
        for invalid in [row.replace(" 42 "," 042 "),row.replace(" 42 ","  42 "),
                        row.replace(" 42 "," 0 "),row.replace(" 35 "," +35 "),
                        row.replace(" product"," product extra"),row.trim_end().to_string()] {
            assert!(InstallationIdentity::parse(invalid.as_bytes()).is_err());
        }
    }
    let excessive = format!("AETP2{}\n"," ".repeat(1017));
    FRESH.store(0, Relaxed);
    let rejected = InstallationIdentity::parse(excessive.as_bytes());
    let invalid = FRESH.load(Relaxed);
    assert!(rejected.is_err());
    eprintln!("fresh (parse,record)={counts:?} excessive={invalid}");
    assert_eq!(invalid,0);
    // Four owned fields plus one canonical serialization. No field vector.
    assert_eq!(counts,[(5,1);3]);
}
'''


class ReceiptCodec(unittest.TestCase):
    def test_receipt_allocations(self):
        core = ROOT / "src/core"
        source = (core / "app/activity/visual/installation_identity.rs").read_text()
        start = source.index("    pub(super) fn record(")
        methods = source[start:source.index("\n}", start)].replace("pub(super) ", "")
        identity = (core / "foundation/identity.rs").read_text()
        pilot(FRESH_COUNTER + hex_module() + "\nmod identity {\n" + identity + "\n}\n" + HARNESS + methods + CASES)
