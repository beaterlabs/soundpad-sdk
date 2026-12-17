fn main() {
    let start = native_heap::snapshot().unwrap();
    let mut blocks = Vec::with_capacity(256);
    for _ in 0..256 {
        blocks.push(std::hint::black_box(vec![7u8; 8192]));
    }
    let held = native_heap::snapshot().unwrap();
    drop(blocks);
    let freed = native_heap::snapshot().unwrap();
    let large = std::hint::black_box(vec![7u8; 2097152]);
    let single = native_heap::snapshot().unwrap();
    drop(large);
    let end = native_heap::snapshot().unwrap();
    assert!(held[0] > start[0] && freed[0] < held[0]);
    assert!(single[0] > freed[0] && end[0] < single[0]);
    for (name, [allocated, committed, reserved]) in [
        ("start", start),
        ("held", held),
        ("freed", freed),
        ("single", single),
        ("end", end),
    ] {
        println!("{name},{allocated},{committed},{reserved}");
    }
}
