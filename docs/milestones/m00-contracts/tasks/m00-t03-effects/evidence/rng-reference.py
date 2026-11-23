"""Independent integer reference for the Rust golden fixtures.

Source: Sebastiano Vigna's public-domain 2015 implementation,
https://prng.di.unimi.it/splitmix.c (inspected 2026-11-23).
This script uses Python arbitrary-precision arithmetic with explicit u64 masks.
"""
MASK = (1 << 64) - 1
for seed in [0, 1, MASK]:
    state = seed
    outputs = []
    for _ in range(4):
        state = (state + 0x9e3779b97f4a7c15) & MASK
        value = ((state ^ (state >> 30)) * 0xbf58476d1ce4e5b9) & MASK
        value = ((value ^ (value >> 27)) * 0x94d049bb133111eb) & MASK
        outputs.append(value ^ (value >> 31))
    print(f'seed={seed}: ' + ', '.join(f'{v:016x}' for v in outputs))
