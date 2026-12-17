#[test]
fn control() {
    let before = native_heap::snapshot().unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {});
    let empty = native_heap::snapshot().unwrap();
    let spawn = |i| {
        std::thread::Builder::new()
            .name(format!("control-{i}"))
            .spawn(|| {})
            .unwrap()
            .join()
            .unwrap();
    };
    spawn(1);
    let one = native_heap::snapshot().unwrap();
    for i in 2..=1000 {
        spawn(i);
    }
    let many = native_heap::snapshot().unwrap();
    for (phase, [a, c, r]) in [
        ("before", before),
        ("runtime", empty),
        ("one_thread", one),
        ("1000_threads", many),
    ] {
        println!("\ncontrol,{phase},{a},{c},{r}");
    }
}
