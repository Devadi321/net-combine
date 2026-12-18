use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Instant;

fn usage() {
    println!("net-combine - download one file using ALL your networks together");
    println!();
    println!("USAGE:");
    println!("  net-combine list");
    println!("  net-combine download <url> [output] [--interfaces wifi,mobile,ethernet] [--chunks 16]");
    println!();
    println!("EXAMPLES:");
    println!("  net-combine list");
    println!("  net-combine download https://example.com/big.zip");
    println!("  net-combine download https://example.com/big.zip big.zip --interfaces en0,en7 --chunks 24");
    println!();
    println!("HOW IT WORKS:");
    println!("  Splits file into chunks. Each chunk downloads through a different");
    println!("  network interface (Wi-Fi, mobile hotspot USB, Ethernet) at same time.");
    println!("  Then merges chunks into one file. Total speed = sum of networks,");
    println!("  IF server supports range downloads (most big file servers do).");
}

fn list_interfaces() -> Vec<String> {
    // Linux: ip -brief addr ; macOS fallback: ifconfig -l
    if let Ok(out) = Command::new("ip").args(["-brief", "addr"]).output() {
        let text = String::from_utf8_lossy(&out.stdout);
        let mut v = Vec::new();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(name), Some(state)) = (parts.next(), parts.next()) {
                let clean = name.split('@').next().unwrap_or(name);
                if clean != "lo" && (state == "UP" || state == "UNKNOWN") {
                    v.push(clean.to_string());
                }
            }
        }
        if !v.is_empty() { return v; }
    }
    if let Ok(out) = Command::new("ifconfig").arg("-l").output() {
        let text = String::from_utf8_lossy(&out.stdout);
        return text.split_whitespace()
            .filter(|s| *s != "lo0" && !s.starts_with("awdl") && !s.starts_with("llw") && !s.starts_with("utun"))
            .map(|s| s.to_string()).collect();
    }
    Vec::new()
}

fn head_size(url: &str) -> Option<u64> {
    let out = Command::new("curl")
        .args(["-sI", "-L", url])
        .output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let mut size = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("content-length:") {
            size = v.trim().parse::<u64>().ok();
        }
    }
    size
}

fn supports_range(url: &str) -> bool {
    let out = Command::new("curl")
        .args(["-s", "-L", "-r", "0-0", "-o", "/dev/null", "-w", "%{http_code}", url])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim() == "206",
        Err(_) => false,
    }
}

fn download_chunk(url: String, iface: Option<String>, start: u64, end: u64, part: PathBuf) -> io::Result<u64> {
    let mut cmd = Command::new("curl");
    cmd.args(["-s", "-L", "--fail", "--retry", "3"]);
    if let Some(i) = &iface {
        cmd.args(["--interface", i]);
    }
    cmd.args(["-r", &format!("{}-{}", start, end), "-o"])
        .arg(&part)
        .arg(&url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(io::Error::new(io::ErrorKind::Other,
            format!("chunk {}-{} via {:?} failed: {}", start, end, iface,
                String::from_utf8_lossy(&out.stderr))));
    }
    Ok(fs::metadata(&part)?.len())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 { usage(); return; }

    match args[1].as_str() {
        "list" => {
            let ifs = list_interfaces();
            if ifs.is_empty() {
                println!("No active interfaces found.");
            } else {
                println!("Active network interfaces ({}):", ifs.len());
                for i in &ifs { println!("  {}", i); }
                println!();
                println!("Connect Wi-Fi + mobile hotspot (USB) + Ethernet together,");
                println!("then run download. More interfaces = more speed.");
            }
        }
        "download" => {
            if args.len() < 3 { usage(); return; }
            let url = args[2].clone();
            let mut output: Option<String> = None;
            let mut interfaces: Vec<String> = Vec::new();
            let mut chunks: u64 = 16;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--interfaces" => {
                        i += 1;
                        if i < args.len() {
                            interfaces = args[i].split(',').map(|s| s.trim().to_string()).collect();
                        }
                    }
                    "--chunks" => {
                        i += 1;
                        if i < args.len() { chunks = args[i].parse().unwrap_or(16).max(1); }
                    }
                    other => { if output.is_none() { output = Some(other.to_string()); } }
                }
                i += 1;
            }
            let output = output.unwrap_or_else(|| {
                url.rsplit('/').next().unwrap_or("download.bin")
                    .split('?').next().unwrap_or("download.bin").to_string()
            });
            if interfaces.is_empty() { interfaces = list_interfaces(); }
            if interfaces.is_empty() {
                eprintln!("No interfaces found. Connect a network first.");
                std::process::exit(1);
            }

            println!("URL: {}", url);
            println!("Networks: {} ({})", interfaces.len(), interfaces.join(", "));

            let size = match head_size(&url) {
                Some(s) if s > 0 => s,
                _ => {
                    eprintln!("Could not get file size. Server may not support chunk download.");
                    eprintln!("Falling back to normal single download...");
                    let st = Command::new("curl").args(["-L", "-o", &output, &url]).status();
                    match st { Ok(s) if s.success() => println!("Saved {}", output),
                               _ => eprintln!("Download failed.") }
                    return;
                }
            };
            println!("Size: {:.2} MB", size as f64 / 1_000_000.0);

            if !supports_range(&url) {
                eprintln!("Server does not support range/chunk download.");
                eprintln!("Combining networks will not help for this server. Normal download...");
                let st = Command::new("curl").args(["-L", "-o", &output, &url]).status();
                match st { Ok(s) if s.success() => println!("Saved {}", output),
                           _ => eprintln!("Download failed.") }
                return;
            }

            // At least 2 chunks per interface for load balancing
            let total_chunks = chunks.max((interfaces.len() as u64) * 2);
            let chunk_size = (size + total_chunks - 1) / total_chunks;
            let tmp = PathBuf::from(format!(".{}.parts", output));
            fs::create_dir_all(&tmp).expect("create parts dir");

            println!("Chunks: {} | each ~{:.2} MB", total_chunks, chunk_size as f64 / 1_000_000.0);
            println!("Downloading using all networks together...");
            let t0 = Instant::now();

            let mut handles = Vec::new();
            for c in 0..total_chunks {
                let start = c * chunk_size;
                if start >= size { break; }
                let end = ((c + 1) * chunk_size - 1).min(size - 1);
                let iface = interfaces[(c as usize) % interfaces.len()].clone();
                let part = tmp.join(format!("part{:05}", c));
                let u = url.clone();
                handles.push(thread::spawn(move || {
                    let r = download_chunk(u, Some(iface.clone()), start, end, part);
                    (c, iface, r)
                }));
            }

            let mut ok = true;
            for h in handles {
                match h.join() {
                    Ok((c, iface, Ok(bytes))) =>
                        println!("  chunk {:02} via {:12} {:.2} MB done", c, iface, bytes as f64 / 1_000_000.0),
                    Ok((c, iface, Err(e))) => {
                        eprintln!("  chunk {:02} via {} FAILED: {}", c, iface, e);
                        ok = false;
                    }
                    Err(_) => { eprintln!("  chunk thread crashed"); ok = false; }
                }
            }
            if !ok {
                eprintln!("Some chunks failed. Parts kept in {:?} - run again to retry.", tmp);
                std::process::exit(1);
            }

            // Merge
            let mut out_file = File::create(&output).expect("create output");
            for c in 0..total_chunks {
                let part = tmp.join(format!("part{:05}", c));
                if !part.exists() { break; }
                let mut f = File::open(&part).expect("open part");
                let mut buf = Vec::new();
                f.read_to_end(&mut buf).expect("read part");
                out_file.write_all(&buf).expect("write output");
            }
            let _ = fs::remove_dir_all(&tmp);
            let secs = t0.elapsed().as_secs_f64();
            let mbps = (size as f64 * 8.0 / 1_000_000.0) / secs;
            println!();
            println!("DONE: {} ({:.2} MB) in {:.1}s = {:.1} Mbps combined",
                output, size as f64 / 1_000_000.0, secs, mbps);
            let _ = Path::new(&output);
        }
        _ => usage(),
    }
}
