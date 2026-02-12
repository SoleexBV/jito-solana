#![allow(clippy::arithmetic_side_effects)]

use {
    criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput},
    rand::{thread_rng, Rng},
    solana_clock::Slot,
    solana_keypair::Keypair,
    solana_ledger::shred::{CodingShredHeader, ShredCommonHeader, ShredVariant},
    solana_signer::Signer,
};

fn create_random_headers() -> (ShredCommonHeader, CodingShredHeader) {
    let mut rng = thread_rng();
    let keypair = Keypair::new();

    let chained = rng.gen_bool(0.5);
    let resigned = if chained { rng.gen_bool(0.5) } else { false };
    let common_header = ShredCommonHeader {
        signature: keypair.sign_message(b"test"),
        shred_variant: ShredVariant::MerkleCode {
            proof_size: rng.gen_range(0..16),
            chained,
            resigned,
        },
        slot: rng.gen::<Slot>(),
        index: rng.gen::<u32>(),
        version: rng.gen::<u16>(),
        fec_set_index: rng.gen::<u32>(),
    };

    let coding_header = CodingShredHeader {
        num_data_shreds: 32,
        num_coding_shreds: 32,
        position: rng.gen_range(0..32),
    };

    (common_header, coding_header)
}

fn bench_bincode_serialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("shred_header_serialization");
    group.throughput(Throughput::Bytes(89)); // Total size of serialized headers

    group.bench_function("bincode", |b| {
        let (common_header, coding_header) = create_random_headers();
        b.iter(|| {
            let mut buffer = vec![0u8; 128];
            bincode::serialize_into(
                black_box(&mut buffer[..]),
                black_box(&(&common_header, &coding_header)),
            )
            .unwrap();
            buffer
        });
    });

    group.bench_function("wincode", |b| {
        let (common_header, coding_header) = create_random_headers();
        b.iter(|| {
            solana_ledger::shred::wincode_impls::serialize_headers(
                black_box(&common_header),
                black_box(&coding_header),
            )
            .unwrap()
        });
    });

    group.finish();
}

fn bench_serialization_different_variants(c: &mut Criterion) {
    let mut group = c.benchmark_group("shred_header_by_variant");
    group.throughput(Throughput::Bytes(89));

    let variants = vec![
        (
            "MerkleCode_unsigned",
            ShredVariant::MerkleCode {
                proof_size: 5,
                chained: false,
                resigned: false,
            },
        ),
        (
            "MerkleCode_resigned",
            ShredVariant::MerkleCode {
                proof_size: 5,
                chained: true,
                resigned: true,
            },
        ),
        (
            "MerkleData_unsigned",
            ShredVariant::MerkleData {
                proof_size: 5,
                chained: false,
                resigned: false,
            },
        ),
        (
            "MerkleData_resigned",
            ShredVariant::MerkleData {
                proof_size: 5,
                chained: true,
                resigned: true,
            },
        ),
    ];

    for (name, variant) in variants.iter() {
        let mut rng = thread_rng();
        let keypair = Keypair::new();

        let common_header = ShredCommonHeader {
            signature: keypair.sign_message(b"test"),
            shred_variant: *variant,
            slot: rng.gen::<Slot>(),
            index: rng.gen::<u32>(),
            version: rng.gen::<u16>(),
            fec_set_index: rng.gen::<u32>(),
        };

        let coding_header = CodingShredHeader {
            num_data_shreds: 32,
            num_coding_shreds: 32,
            position: 0,
        };

        group.bench_with_input(
            BenchmarkId::new("bincode", name),
            &(common_header, coding_header),
            |b, (common, coding)| {
                b.iter(|| {
                    let mut buffer = vec![0u8; 128];
                    bincode::serialize_into(
                        black_box(&mut buffer[..]),
                        black_box(&(common, coding)),
                    )
                    .unwrap();
                    buffer
                });
            },
        );

        group.bench_with_input(
            BenchmarkId::new("wincode", name),
            &(common_header, coding_header),
            |b, (common, coding)| {
                b.iter(|| {
                    solana_ledger::shred::wincode_impls::serialize_headers(
                        black_box(common),
                        black_box(coding),
                    )
                    .unwrap()
                });
            },
        );
    }

    group.finish();
}

fn bench_batch_serialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("shred_header_batch");

    for batch_size in [10, 100, 1000].iter() {
        let headers: Vec<_> = (0..*batch_size).map(|_| create_random_headers()).collect();

        group.throughput(Throughput::Bytes(89 * batch_size));

        group.bench_with_input(
            BenchmarkId::new("bincode", batch_size),
            &headers,
            |b, headers: &Vec<(ShredCommonHeader, CodingShredHeader)>| {
                b.iter(|| {
                    headers
                        .iter()
                        .map(|(common, coding)| {
                            let mut buffer = vec![0u8; 128];
                            bincode::serialize_into(
                                black_box(&mut buffer[..]),
                                black_box(&(common, coding)),
                            )
                            .unwrap();
                            buffer
                        })
                        .collect::<Vec<_>>()
                });
            },
        );

        group.bench_with_input(
            BenchmarkId::new("wincode", batch_size),
            &headers,
            |b, headers: &Vec<(ShredCommonHeader, CodingShredHeader)>| {
                b.iter(|| {
                    headers
                        .iter()
                        .map(|(common, coding)| {
                            solana_ledger::shred::wincode_impls::serialize_headers(
                                black_box(common),
                                black_box(coding),
                            )
                            .unwrap()
                        })
                        .collect::<Vec<_>>()
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_bincode_serialization,
    bench_serialization_different_variants,
    bench_batch_serialization,
);
criterion_main!(benches);
