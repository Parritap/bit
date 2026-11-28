use crate::utils::path;
use file_mode::{Mode, ModePath};
use std::fs::symlink_metadata;
use std::io::Error;
use std::os::macos::fs::MetadataExt;
use std::time::SystemTime;

pub fn populate_index() -> Result<(), Error> {
    let bit_dir = path::check_bit_dir()?;

    print_mode("./Cargo.toml")?;
    Ok(())
}

//TODO: Print each bit of the mode of the file in a printable format.
//
fn print_mode(path: &str) -> Result<(), std::io::Error> {
    //let file_mode: Mode = Path::new(path).mode().unwrap();
    let metadata = symlink_metadata(path)?;
    println!("last modified date: {}", metadata.st_mtime()); // prints the last modification time of
    // the file.
    Ok(())
}

struct IndexEntry<'E> {
    metadata: FileMetadata,
    file_name: &'E str,
    path: &'E str,
    hash: &'E str,
}

struct FileMetadata {
    st_mtime: SystemTime,
    mode: Mode,
    st_size: u64,
}
