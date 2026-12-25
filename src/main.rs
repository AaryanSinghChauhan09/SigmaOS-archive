// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-archive — create/list/extract tar, tar.gz, zip archives.

#![forbid(unsafe_code)]

use sigmaos_archive_lib::{extract, list, ArchiveError, Format};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!(
        "usage:\n  \
         sigmaos-archive c <archive> <path...>   create (.tar/.tar.gz/.tgz/.zip by extension)\n  \
         sigmaos-archive t <archive>            list members\n  \
         sigmaos-archive x <archive> [--out DIR] extract (default: cwd)"
    );
    std::process::exit(2);
}

fn run() -> Result<(), ArchiveError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        usage();
    };
    match cmd {
        "c" | "create" => {
            if args.len() < 3 {
                usage();
            }
            let archive = PathBuf::from(&args[1]);
            let format = Format::for_output(&archive)?;
            let inputs: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
            sigmaos_archive_lib::create(&archive, &inputs, format)?;
            eprintln!("created {}", archive.display());
        }
        "t" | "list" => {
            if args.len() != 2 {
                usage();
            }
            let archive = PathBuf::from(&args[1]);
            for m in list(&archive)? {
                println!(
                    "{}\t{}\t{}",
                    if m.is_dir { "d" } else { "-" },
                    m.size,
                    m.path
                );
            }
        }
        "x" | "extract" => {
            if args.len() < 2 {
                usage();
            }
            let archive = PathBuf::from(&args[1]);
            let mut out = PathBuf::from(".");
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--out" => {
                        i += 1;
                        out = PathBuf::from(args.get(i).ok_or_else(|| {
                            ArchiveError::Codec("--out requires a directory".into())
                        })?);
                    }
                    s => return Err(ArchiveError::Codec(format!("unexpected arg: {s}"))),
                }
                i += 1;
            }
            let members = extract(&archive, &out)?;
            eprintln!("extracted {} members to {}", members.len(), out.display());
        }
        _ => usage(),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-archive: {e}");
            ExitCode::from(1)
        }
    }
}
