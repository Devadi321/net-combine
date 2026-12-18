# net-combine

Rust program to combine all networks into one for faster downloading.

Splits a file into chunks and downloads chunks in parallel through
different interfaces (Wi-Fi, mobile USB tethering, Ethernet), then merges.
Total speed = sum of networks, if server supports range downloads.

## Build
cargo build --release

## Use
./target/release/net-combine list
./target/release/net-combine download https://example.com/big.zip
./target/release/net-combine download <url> <output> --interfaces en0,en7 --chunks 24

Requires curl installed.
Note: this combines networks for downloads. It does not bond networks
for normal browsing/gaming - that needs a bonding VPN/server (e.g. Speedify).
