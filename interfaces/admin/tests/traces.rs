use aether_admin::traces::{MAX_INPUT, read};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::PathBuf};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("traces-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn file(&self, text: &str) -> PathBuf {
        let path = self.0.join("data");
        fs::write(&path, text).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn clock_and_overlaps_are_not_added_to_elapsed_time() {
    let fixture = Fixture::new("wall");
    let mut rows = String::new();
    for (id, parent, name, start, wall) in [
        (1, 0, "clock.realtime", 0, 1_700_000_000_000_000_000u64),
        (3, 2, "b", 15, 60),
        (2, 0, "a", 0, 100),
        (4, 2, "c", 55, 40),
    ] {
        rows += &json!({"v":1,"stage":name,"pid":8,"id":id,"parent":parent,
            "start_ns":9007199254740993u64 + start as u64,"wall_ns":wall,"cpu_ns":3,"bytes":2})
        .to_string();
        rows.push('\n');
    }
    let trace = read(&fixture.file(&rows)).unwrap();
    assert_eq!(trace["duration"], 100);
    assert_eq!(trace["rows"].as_array().unwrap().len(), 3);
    assert_eq!(trace["rows"][0]["own"], 20);
    assert_eq!(trace["rows"][1]["offset"], 15);
}

#[test]
fn details_and_aggregates_retain_only_known_fields() {
    let fixture = Fixture::new("profile");
    let mut capture = json!({"v":2,"generation":"1","pid":1,"closed":true,"fragmented":false,
        "loss":{"full":"3","invalid":"1","depth":"0","disconnected":"0"},"discarded":"2",
        "events":[{"name":"launch","module":"core","file":"src/main.rs","line":3,
        "thread":"4","trace":"5","span":"1","parent":null,"start_ns":"600","end_ns":"670",
        "exclusive_ns":null,"cpu_ns":"20","outcome":"Error","bytes":"30","private":"do-not-copy"}]});
    let data = read(&fixture.file(&capture.to_string())).unwrap();
    assert_eq!(data["loss"], 4);
    assert_eq!(data["discarded"], 2);
    assert_eq!(data["rows"][0]["cpu"], 20);
    assert_eq!(data["rows"][0]["duration"], 70);
    assert!(data["rows"][0]["own"].is_null());
    assert!(!data.to_string().contains("do-not-copy"));
    capture.as_object_mut().unwrap().remove("events");
    capture["methods"] = json!([{"name":"A","calls":"2","errors":"1","total_ns":"1000","max_ns":"600","bytes":"1","exclusive_ns":"400"}]);
    let methods = read(&fixture.file(&capture.to_string())).unwrap();
    assert!(methods["duration"].is_null());
    assert_eq!(methods["rows"][0]["calls"], 2);
    assert_eq!(methods["rows"][0]["own"], 400);
}

#[test]
fn invalid_inputs_fail_closed() {
    assert_eq!(MAX_INPUT, 67_108_864);
    let fixture = Fixture::new("invalid");
    for value in [
        "",
        "{}",
        "{\"v\":3}",
        "{\"v\":2,\"events\":[{}]}",
        "{\"v\":1}\n{",
    ] {
        assert!(read(&fixture.file(value)).is_err());
    }
    let path = fixture.file("{}");
    let link = fixture.0.join("alias");
    symlink(&path, &link).unwrap();
    assert!(read(&link).is_err());
    fs::File::create(&path)
        .unwrap()
        .set_len(MAX_INPUT + 1)
        .unwrap();
    assert!(read(&path).is_err());
}
