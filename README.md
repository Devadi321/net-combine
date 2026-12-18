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

## Phone (Android / Termux)
1. Settings > Developer options > enable "Mobile data always active"
   (keeps mobile data ON while Wi-Fi connected)
2. Connect Wi-Fi, keep mobile data ON
3. Termux:
   pkg install rust curl git
   git clone https://github.com/Devadi321/net-combine
   cd net-combine
   cargo build --release
   ./target/release/net-combine list
   ./target/release/net-combine download <file-url>

Typical Android interfaces: wlan0 = Wi-Fi, rmnet_data0 / ccmni0 = mobile data.
If auto list misses one: --interfaces wlan0,rmnet_data0
Note: some phones/ROMs block apps binding to mobile interface without root.
If chunk via mobile fails, that is the phone blocking it, not the program.
