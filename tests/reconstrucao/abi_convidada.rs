#[test]
fn page_contract_and_call_boundary() {
    use aether::execution::abi::Invocation;

    assert_eq!(aether::linux::PAGE_SIZE, 16_384);
    assert_eq!(aether::android::package::LIBRARY_ALIGNMENT, 16_384);
    let args = [i64::MIN, i64::MAX, 0];
    assert!(Invocation::Int64(&args[..2]).check().is_ok());
    let unsupported = Invocation::Int64(&args);
    assert_eq!(unsupported.check().unwrap_err().0, 3);
    // A report can describe a rejected invocation without executing it.
    assert_eq!(
        unsupported.declaration("sample"),
        "int64_t sample(int64_t, int64_t, int64_t)"
    );
}
