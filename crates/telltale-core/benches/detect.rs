// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! TLT-SRS-033: one classification within 10 ms median on the reference
//! machine, excluding process start. `detect` is measured against the live
//! session (probes, logind, environment); `classify` is the pure step.
//! Run: `cargo bench -p telltale-core --bench detect`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use telltale_core::{ProbeOutcome, SystemProbes, XServer, classify, detect};

fn benches(c: &mut Criterion) {
    c.bench_function("detect (live session)", |b| {
        b.iter(|| detect(black_box(&SystemProbes::new())));
    });
    let outcome = ProbeOutcome {
        wayland_reachable: true,
        x_socket_present: true,
        x_server: XServer::NotProbed,
    };
    c.bench_function("classify (pure)", |b| {
        b.iter(|| classify(black_box(outcome)));
    });
}

criterion_group!(group, benches);
criterion_main!(group);
