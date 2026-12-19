use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use floord::UNKNOWN;
use floord::services::{cleanup_service, saving_service};
use std::fs::{create_dir, create_dir_all, remove_dir_all};
use std::time::Duration;
use tempfile::{TempDir, tempdir_in};

fn floord_empty_benchmark(c: &mut Criterion) {
    let tmp = tempdir_in(".").unwrap();
    let tmp = tmp.path();

    let secs = Duration::new(0, 0);

    c.bench_function("empty folder", |b| {
        b.iter(|| saving_service(tmp, &secs, false, &None, &None))
    });

    remove_dir_all(tmp).unwrap()
}

fn floord_10k_benchmark(c: &mut Criterion) {
    let tmp = tempdir_in(".").unwrap();
    let tmp = tmp.path();
    let secs = Duration::new(300, 0);
    let max = 10_000;

    for i in 0..max {
        create_dir(tmp.join(i.to_string())).unwrap()
    }

    c.bench_function("10k not moving", |b| {
        b.iter(|| saving_service(tmp, &secs, false, &None, &None))
    });

    remove_dir_all(tmp).unwrap()
}

fn floord_500_move_dirs_benchmark(c: &mut Criterion) {
    let max = 500;
    let setup = || {
        let tmp = tempdir_in(".").unwrap();
        for i in 0..max {
            create_dir(tmp.path().join(i.to_string())).unwrap();
        }
        tmp
    };
    let move_dirs = |tmp: &mut TempDir| {
        saving_service(tmp.path(), &Duration::ZERO, false, &None, &None).unwrap()
    };

    // Check consecutive runs outside the timing loop.
    for _ in 0..2 {
        let mut tmp = setup();
        let report = move_dirs(&mut tmp);
        assert_eq!(report.saved, max);
        assert!(report.failed.is_empty());
        assert_eq!(tmp.path().join(UNKNOWN).read_dir().unwrap().count(), max);
    }

    c.bench_function("500 moving dirs", |b| {
        // Keep one directory tree alive at a time and drop it after timing.
        b.iter_batched_ref(setup, move_dirs, BatchSize::PerIteration)
    });
}

fn cleanup_empty_dir(c: &mut Criterion) {
    let tmp = tempdir_in(".").unwrap();
    let path = tmp.path();
    let duration = Duration::ZERO;
    c.bench_function("cleanup empty dir", |b| {
        b.iter(|| {
            cleanup_service(
                &vec![path],
                &duration,
                &duration,
                false,
                false,
                &None,
                &None,
            )
            .unwrap();
        })
    });
}

fn cleanup_10k_dir_not_moving(c: &mut Criterion) {
    let tmp = tempdir_in(".").unwrap();
    let path = tmp.path();
    let size = 10_000;
    for i in 0..size {
        create_dir_all(path.join(format!("asdf{i}"))).unwrap();
    }

    let paths = vec![path];
    let cleanup = || {
        cleanup_service(
            &paths,
            &Duration::MAX,
            &Duration::ZERO,
            false,
            false,
            &None,
            &None,
        )
        .unwrap()
    };
    for _ in 0..2 {
        let report = cleanup();
        assert_eq!(report.cleaned, 0);
        assert_eq!(report.skipped, size);
    }

    c.bench_function("cleanup 10k dir not moving", |b| b.iter(cleanup));
}

criterion_group!(
    benches,
    floord_empty_benchmark,
    floord_10k_benchmark,
    cleanup_empty_dir,
    cleanup_10k_dir_not_moving,
    floord_500_move_dirs_benchmark,
);
criterion_main!(benches);
