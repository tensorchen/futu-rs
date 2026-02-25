use std::io::Result;

fn main() -> Result<()> {
    let proto_files: Vec<String> = std::fs::read_dir("proto")
        .expect("proto directory not found")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if path.extension().map_or(false, |ext| ext == "proto") {
                Some(path.to_string_lossy().to_string())
            } else {
                None
            }
        })
        .collect();

    prost_build::Config::new()
        .out_dir("src/pb")
        .compile_protos(&proto_files, &["proto/"])?;

    Ok(())
}
