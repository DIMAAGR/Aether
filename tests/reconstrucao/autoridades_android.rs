#[test]
fn lost_broker_is_not_hidden_service() {
    use aether::{android::netd, linux::BinderFixturePrincipal};
    use std::os::unix::net::UnixStream;

    for principal in [
        BinderFixturePrincipal::Shell,
        BinderFixturePrincipal::SystemServer,
    ] {
        let (endpoint, broker) = UnixStream::pair().unwrap();
        drop(broker);
        // A missing reply must not look like a successful visibility query.
        assert!(netd::visible(endpoint, principal).is_err());
    }
}
