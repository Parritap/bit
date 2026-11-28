use io::Error;
use std::{
    io,
    path::{Path, PathBuf},
};

pub fn find_bit_dir() -> Option<PathBuf> {
    // Walk up (higher up) from the current directory until a .bit folder is found.
    let mut current = std::env::current_dir().ok()?;

    loop {
        let candidate = current.join(".bit");
        if candidate.is_dir() {
            return Some(candidate);
        }

        //This pop allow us to go even until the system root folder.
        if !current.pop() {
            return None;
        }
    }
}

///Checks whether a bit dir is present, else, raise an error.
pub fn check_bit_dir() -> Result<PathBuf, Error> {
    if let Some(value) = find_bit_dir() {
        Ok(value)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No bit repo found ",
        ))
    }
}

pub fn check_file_in_bit(file_path: &str) -> bool {
    let bit_dir = check_bit_dir().unwrap();
    return bit_dir.push(file_path).;
}
