"""AET-247. Exercise attribute classification and the selection phase of project."""
import re
import unittest

from .class_qualification import qualification
from .package_snapshots import app_types, part, source
from .selecao import function
from .constant_modules import pilot


def assembly():
    launcher = source("launcher")
    attrs = part(launcher, "pub(super) use crate::core::constants::android::manifest::", "/// Keys that change")
    attrs = attrs.replace("ALLOW_TASK_REPARENTING,", "", 1).replace("UI_OPTIONS,", "", 1)
    eligibility = source("launcher/eligibility").replace("pub(super) fn ", "fn ")
    checks = eligibility[eligibility.index("fn check_activity("):]
    return (app_types() + attrs.replace("pub(super) ", "")
            + "\nconst TARGET_ACTIVITY:AndroidAttr=attr(\"targetActivity\",0x01010202);\n"
            + checks + function(launcher, "check_alias"))


class LauncherSelection(unittest.TestCase):
    def test_attributes(self):
        src = assembly()
        marker = "#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) struct Attribute"
        self.assertEqual(src.count(marker), 1)
        src = src.replace(marker, marker.replace("Clone, ", ""))
        known = function(source("launcher/eligibility"), "known")
        self.assertEqual(src.count(known), 1)
        src = src.replace(known, known.replace("{", "{ CALLS.fetch_add(1,Relaxed);", 1))
        pilot(src + r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static CLONES:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
impl Clone for Attribute{
    fn clone(&self)->Self{
        CLONES.fetch_add(1,Relaxed);
        Self{namespace:self.namespace.clone(),name:self.name.clone(),
             resource_id:self.resource_id,value:self.value.clone()}
    }
}
fn main(){
    let name=||field(NAME,Value::Str(".Screen".into()));
    let unknown=||field(attr("future",0x0101ffff),Value::Bool(true));
    let refused=||field(attr("logo",0x010102be),Value::Reference(1));
    let check=|attributes:&[Attribute]|check_activity(&Element{tag:"activity",attributes});
    check(&[unknown(),unknown()]).unwrap();
    let strict=[unknown()];
    assert!(check_attributes(&Element{tag:"service",attributes:&strict},ACTIVITY).is_err());
    let mut by_name=name();by_name.resource_id=None;
    assert!(check(&[name(),by_name,refused()]).unwrap_err().to_string().contains("android:name"));
    assert!(check(&[refused(),name(),name()]).unwrap_err().to_string().contains("android:logo"));
    let mut foreign=name();foreign.resource_id=None;foreign.namespace=None;
    check(&[name(),foreign]).unwrap();
    let mut by_id=name();by_id.name="foreign".into();
    assert!(check(&[name(),by_id]).unwrap_err().to_string().contains("android:foreign"));
    let attrs=[field(PERMISSION,Value::Str("perm".into()))];
    let alias=Element{tag:"activity-alias",attributes:&attrs};
    check_alias(&alias,true).unwrap();assert!(check_alias(&alias,false).is_err());
    let attrs=[name(),field(LABEL,Value::Reference(9)),field(NO_HISTORY,Value::Bool(true))];
    CALLS.store(0,Relaxed);CLONES.store(0,Relaxed);
    check(&attrs).unwrap();
    assert_eq!((CLONES.load(Relaxed),CALLS.load(Relaxed)),(0,attrs.len()));
}
""")

    def test_class_lookup(self):
        selection = part(source("launcher"), "fn project(", "    let icon = match alias_icon")
        probe = "let unique = |class: &str| {"
        self.assertEqual(selection.count(probe), 1)
        selection = selection.replace(probe, probe + " LOOKUPS.fetch_add(1,Relaxed);")
        class_name = function(source("app_info/attributes"), "class_name").replace("pub(super) ", "")
        pilot(assembly() + "\n" + qualification() + class_name
              + FIXTURE + selection + r"""
    Ok(ActivityInfo{name:name.into(),component,target:target_activity,exported,
       icon:alias_icon,label:alias_label.1,source:element.string(NAME)?.unwrap()})
}
fn main(){
    let mut app=ApplicationInfo{item:Item{package_name:Some("demo".into())},
        enabled:true,target_sdk_version:30};
    let mut costs=vec![];
    for alias in [false,true]{
        let mut m=fixture(alias);
        let launcher=project(&m,&app,false,None,0).unwrap();
        assert!(launcher.exported);assert_eq!(launcher.component,0);
        assert_eq!(launcher.target.as_deref(),alias.then_some("demo.Hidden"));
        assert_eq!(launcher.label.as_deref(),alias.then_some("alias"));
        assert_eq!(launcher.icon,if alias{42}else{0});
        LOOKUPS.store(0,Relaxed);
        assert_eq!(project(&m,&app,false,Some("demo.Main"),0).unwrap(),launcher);
        assert_eq!(LOOKUPS.load(Relaxed),if alias{2}else{1});
        for (class,expected,index,exported) in [("demo.Visible",".Visible",2,true),
                                              ("demo.Hidden",".Hidden",1,false)]{
            LOOKUPS.store(0,Relaxed);
            let selected=project(&m,&app,false,Some(class),0).unwrap();
            let calls=LOOKUPS.load(Relaxed);
            assert_eq!(selected,ActivityInfo{name:class.into(),component:index,target:None,
                exported,icon:0,label:None,source:expected.into()});
            costs.push((calls,if alias && index==2{3}else{2}));
        }
        assert_eq!(project(&m,&app,true,Some("demo.OtherAlias"),91).unwrap_err().kind(),
            ErrorKind::WouldBlock);
        assert!(project(&m,&app,false,Some("demo.Missing"),0).is_err());
        app.target_sdk_version=31;
        let error=project(&m,&app,false,Some("demo.Missing"),0).unwrap_err();
        assert!(error.to_string().contains("unavailable launcher"));
        app.target_sdk_version=30;
        m.activity_declarations[2].enabled=false;
        assert!(project(&m,&app,false,Some("demo.Visible"),0).is_err());
        m.activity_declarations[2].enabled=true;
        m.activity_declarations.push(declaration("demo.Visible",false));
        assert!(project(&m,&app,false,Some("demo.Visible"),0).is_err());
        if alias{
            m.activity_declarations[1].is_alias=true;
            assert!(project(&m,&app,false,Some("demo.Hidden"),0).is_err());
            m.activity_declarations[1].is_alias=false;
            m.activity_declarations.push(declaration("demo.Hidden",false));
            assert!(project(&m,&app,false,Some("demo.Hidden"),0).is_err());
        }
    }
    assert!(costs.iter().all(|(actual,expected)|actual==expected),"{costs:?}");
}
""")


FIXTURE = r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
struct Declaration{name:String,is_alias:bool,enabled:bool,target_activity:Option<String>}
struct Item{package_name:Option<String>}
struct ApplicationInfo{item:Item,enabled:bool,target_sdk_version:i32}
#[derive(Debug,PartialEq)]
struct ActivityInfo{name:String,component:usize,target:Option<String>,exported:bool,
    icon:i32,label:Option<String>,source:String}
struct Filter{activity:usize}
struct Declared{
    launcher:Option<Vec<Attribute>>,launcher_alias:Option<(Vec<Attribute>,Vec<Attribute>)>,
    explicit_activities:Vec<(usize,Vec<Attribute>)>,activity_filters:Vec<Filter>,
}
struct Manifest{package:String,launcher_activity:Option<String>,target_sdk:Option<String>,
    activity_declarations:Vec<Declaration>,declared:Declared}
fn alias_info(_: &Manifest,_:&ApplicationInfo,low_ram:bool,index:usize,flags:i64)->io::Result<ActivityInfo>{
    assert_eq!((index,flags,low_ram),(3,91,true));Err(ErrorKind::WouldBlock.into())
}
fn declaration(name:&str,is_alias:bool)->Declaration{
    Declaration{name:name.into(),is_alias,enabled:true,target_activity:is_alias.then(||"demo.Hidden".into())}
}
fn fixture(alias:bool)->Manifest{
    let name=|class:&str|field(NAME,Value::Str(class.into()));
    let hidden=||vec![name(".Hidden"),field(EXPORTED,Value::Bool(false))];
    Manifest{package:"demo".into(),launcher_activity:Some("demo.Main".into()),target_sdk:Some("30".into()),
        activity_declarations:vec![declaration("demo.Main",alias),declaration("demo.Hidden",false),
            declaration("demo.Visible",false),declaration("demo.OtherAlias",true)],
        declared:Declared{
            launcher:(!alias).then(||vec![name(".Main")]),
            launcher_alias:alias.then(||(vec![name(".Main"),field(TARGET_ACTIVITY,Value::Str(".Hidden".into())),
                field(LABEL,Value::Str("alias".into())),field(ICON,Value::Reference(42))],hidden())),
            explicit_activities:vec![(1,hidden()),(2,vec![name(".Visible")])],
            activity_filters:vec![Filter{activity:2}],
        }}
}
"""
