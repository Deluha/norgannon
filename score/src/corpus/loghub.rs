//! Eight samples of LogHub. Their licence allows research use only, so they are downloaded and
//! never committed. score/files/SOURCES.md says more.

use super::{Sample, Time};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::Command;

const FROM: &str = "https://raw.githubusercontent.com/logpai/loghub/\
    dd61d0952749ee7963bde24220d1be5ede023033";
const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fetched");
const LICENCE: &str = "\
LogHub's licence allows research use only. Never commit these files or quote lines from them.
Cite: Jieming Zhu, Shilin He, Pinjia He, Jinyang Liu, Michael R. Lyu. Loghub: A Large Collection
of System Log Datasets for AI-driven Log Analytics. ISSRE 2023.";

struct Source {
    name: &'static str,
    time: &'static str,
    /// SHA-256 of the log and of the table with the labels.
    log: &'static str,
    table: &'static str,
}

const SOURCES: [Source; 8] = [
    Source {
        name: "OpenSSH",
        time: "^[A-Z][a-z]{2} [ 0-9][0-9] [0-9]{2}:[0-9]{2}:[0-9]{2}",
        log: "1e4912727fa88245113d41b16a0cd25ceadba7f931e1c406542885b91254264f",
        table: "c0996a11545f4b94b435993760afa441a9e373f7bfc9e787afdb8e62f65acb4f",
    },
    Source {
        name: "Spark",
        time: "^[0-9]{2}/[0-9]{2}/[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}",
        log: "2e8b9a37fc5c238253e0b8e18a8bd5e489671def91767ae1192d28c8e1f95901",
        table: "d7df75f6839b6bcf98ff020b6b0b6e2ee89d8cc53ee3d08d441bd42fd84a2cb5",
    },
    Source {
        name: "Hadoop",
        time: "^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2},[0-9]{3}",
        log: "9ecaeb807d50d5fb5a20982ea66f1c8d32545259a51ce7456c1ab78db0509732",
        table: "e88e5bf99d7f23f482517cc79290ad75b90d914af5d6114176e8bbf0f8ae0fad",
    },
    Source {
        name: "OpenStack",
        // After the name of a file, which holds a time of its own.
        time: "[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3}",
        log: "025a1bc64ff5b2ef4a4bda6c4ad5c5c5f18478b71cd1ad2b0676e01625629f2f",
        table: "ecc88e7909777181824260e9bdacd1469bd24d55131d6fc14e9c8c17edc49ff0",
    },
    Source {
        name: "Linux",
        time: "^[A-Z][a-z]{2} [ 0-9][0-9] [0-9]{2}:[0-9]{2}:[0-9]{2}",
        log: "b3e20bc1afe732ab1bf3ed1de4bf9c809e4194e02f7dea911d918e5342e8e173",
        table: "7c86d7b0ecb961a25f00d9475a154df97613b9974f31ce142a146caa2017c71e",
    },
    Source {
        name: "Apache",
        time: r"^\[[A-Z][a-z]{2} [A-Z][a-z]{2} [ 0-9][0-9] [0-9]{2}:[0-9]{2}:[0-9]{2} [0-9]{4}\]",
        log: "c7efa3eb686e3a96bd2f8f4457b2a7887e9cf2f3649327f1b4e87af841363ce8",
        table: "54331d12eedf513f2127f4d89f0284c8b15fddfa5471103abf9db2c73d737778",
    },
    Source {
        name: "HDFS",
        time: "^[0-9]{6} [0-9]{6}",
        log: "7c967000980c086ed55fa6544ba4f05fe66d44622795e890c68caf8bbb635035",
        table: "729df59774e3dde934044028546d2a55d5e3d4370b9d12fcebbe4c087b2bf7b4",
    },
    Source {
        name: "Zookeeper",
        time: "^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2},[0-9]{3}",
        log: "e40e0af5ef9eb6e4097200f260b9d1f626b3676f861a432e87977242e75543d8",
        table: "e4a450c67595828103cfab049d971f54eee778fdded061222ba6581bed2a210a",
    },
];

pub fn names() -> impl Iterator<Item = &'static str> {
    SOURCES.iter().map(|source| source.name)
}

/// Is any of it there? If a part is missing, reading that part says so.
pub fn is_fetched() -> bool {
    let there = |source: &Source| Path::new(FOLDER).join(&files(source)[1].0).exists();
    SOURCES.iter().any(there)
}

/// The two files of a sample, each with the hash it must have.
fn files(source: &Source) -> [(String, &'static str); 2] {
    let log = format!("{}_2k.log", source.name);
    [(format!("{log}_structured.csv"), source.table), (log, source.log)]
}

fn check(name: &str, bytes: &[u8], hash: &str) -> Result<(), String> {
    let found = format!("{:x}", Sha256::digest(bytes));
    if found == hash {
        return Ok(());
    }
    Err(format!(
        "{name} is not the file we measured, so it is refused.\n  expected {hash}\n  found    {found}"
    ))
}

fn read(name: &str, hash: &str) -> Result<Vec<u8>, String> {
    let path = Path::new(FOLDER).join(name);
    let bytes = fs::read(&path)
        .map_err(|e| format!("score/fetched/{name}: {e}. Run: cargo score --fetch"))?;
    check(&format!("score/fetched/{name}"), &bytes, hash)?;
    Ok(bytes)
}

pub fn load(name: &str) -> Result<Sample, String> {
    let source = SOURCES.iter().find(|source| source.name == name);
    let source = source.ok_or_else(|| format!("LogHub has no sample {name}"))?;
    let [(table, table_hash), (log, log_hash)] = files(source);
    let bytes = read(&log, log_hash)?;
    let labels = labels(&read(&table, table_hash)?).map_err(|e| format!("{table}: {e}"))?;
    let lines = bytes.split_inclusive(|&byte| byte == b'\n').count();
    if labels.len() != lines {
        return Err(format!("{log} has {lines} lines, but {table} has {} rows", labels.len()));
    }
    let (name, time) = (name.to_string(), Time::like(source.time));
    Ok(Sample { name, bytes, time, labels: Some(labels), protectable: None })
}

fn labels(table: &[u8]) -> Result<Vec<String>, String> {
    let mut reader = csv::Reader::from_reader(table);
    let header = reader.headers().map_err(|e| e.to_string())?;
    let column = header.iter().position(|name| name == "EventId").ok_or("no column EventId")?;
    let rows = reader.records().map(|row| Ok(row.map_err(|e| e.to_string())?[column].to_string()));
    rows.collect()
}

/// Downloads what is not there yet, and accepts only the very files that were measured.
pub fn fetch() -> Result<(), String> {
    println!("{LICENCE}\n");
    let folder = Path::new(FOLDER);
    fs::create_dir_all(folder).map_err(|e| format!("{FOLDER}: {e}"))?;
    for source in &SOURCES {
        for (name, hash) in files(source) {
            let path = folder.join(&name);
            if path.exists() {
                let again = "Delete it and run cargo score --fetch again.";
                read(&name, hash).map_err(|e| format!("{e}\n{again}"))?;
                println!("score/fetched/{name}: already there");
                continue;
            }
            download(&format!("{FROM}/{}/{name}", source.name), &path, hash)?;
            println!("score/fetched/{name}: downloaded");
        }
    }
    Ok(())
}

/// Writes under another name first, so that half a file is never taken for a whole one.
fn download(address: &str, path: &Path, hash: &str) -> Result<(), String> {
    let part = path.with_extension("part");
    let mut curl = Command::new("curl");
    curl.args(["-fsSL", "--retry", "3", "-o"]).arg(&part).arg(address);
    let status = curl.status().map_err(|e| format!("curl does not start: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(&part);
        return Err(format!("curl could not download {address}"));
    }
    let checked = fs::read(&part)
        .map_err(|e| format!("{}: {e}", part.display()))
        .and_then(|bytes| check(address, &bytes, hash));
    if checked.is_err() {
        let _ = fs::remove_file(&part);
        return checked;
    }
    fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_file_is_refused() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(check("empty", b"", empty).is_ok());
        assert!(check("empty", b"x", empty).unwrap_err().contains("refused"));
    }

    #[test]
    fn labels_come_from_the_right_column() {
        let table = b"LineId,Content,EventId\r\n1,\"a, \"\"b\"\"\",E7\r\n2,c,E1\r\n";
        assert_eq!(labels(table).unwrap(), ["E7", "E1"]);
        assert!(labels(b"LineId,Content\n1,a\n").is_err());
    }
}
