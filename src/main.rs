//! SigmaOS-desktop-library — desktop shell config CLI.
//!
//! Edits a Hyprland/SigmaOS-style config file (key = value, monitor=,
//! bind=MODS, KEY, DISPATCHER, ARG, exec-once = CMD).
//!
//!   show <file>                        print normalized config
//!   validate <file>                    parse-check a config
//!   new <file>                         create empty config
//!   set <file> <key> <value>           set general option
//!   monitor <file> <spec>              add monitor line
//!   bind <file> <mods> <key> <disp> <arg>   add keybind
//!   exec <file> <cmd>                  add exec-once
//!   unbind <file> <mods> <key>         remove matching keybinds
//!   list <file>                        summary of contents

use sigmaos_desktop_library::DesktopConfig;
use std::process::ExitCode;

fn load(path: &str) -> Result<DesktopConfig, String> {
    if std::path::Path::new(path).exists() {
        DesktopConfig::load(path).map_err(|e| e.to_string())
    } else {
        Ok(DesktopConfig::new())
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!(
            "usage: desktop-library show|validate|new|set|monitor|bind|exec|unbind|list <file> ..."
        );
        return ExitCode::from(2);
    }
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    let cmd = args[0].as_str();
    let file = args[1].as_str();

    match cmd {
        "new" => match DesktopConfig::new().save(file) {
            Ok(()) => {
                println!("created {file}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(e.to_string()),
        },
        "show" | "validate" => match load(file).and_then(|c| {
            DesktopConfig::parse(&c.render())
                .map_err(|e| e.to_string())
                .map(|_| c)
        }) {
            Ok(c) => {
                if cmd == "show" {
                    print!("{}", c.render());
                } else {
                    println!(
                        "valid: {} general, {} monitor(s), {} bind(s), {} exec-once",
                        c.general_options().len(),
                        c.monitors().len(),
                        c.binds().len(),
                        c.exec_once_commands().len()
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "list" => match load(file) {
            Ok(c) => {
                println!("general: {}", c.general_options().len());
                for (k, v) in c.general_options() {
                    println!("  {k} = {v}");
                }
                for m in c.monitors() {
                    println!("monitor: {m}");
                }
                for b in c.binds() {
                    println!("bind: {}+{} -> {} {}", b.mods, b.key, b.dispatcher, b.arg);
                }
                for e in c.exec_once_commands() {
                    println!("exec-once: {e}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        "set" => {
            let (Some(k), Some(v)) = (args.get(2), args.get(3)) else {
                return ExitCode::from(2);
            };
            match load(file).and_then(|mut c| {
                c.general(k, v.clone())
                    .map_err(|e| e.to_string())
                    .map(|_| c)
            }) {
                Ok(c) => match c.save(file) {
                    Ok(()) => {
                        println!("set {k} = {v}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e),
            }
        }
        "monitor" => {
            let Some(spec) = args.get(2) else {
                return ExitCode::from(2);
            };
            match load(file).and_then(|mut c| {
                c.monitor(spec.clone())
                    .map_err(|e| e.to_string())
                    .map(|_| c)
            }) {
                Ok(c) => match c.save(file) {
                    Ok(()) => {
                        println!("added monitor {spec}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e),
            }
        }
        "bind" => {
            if args.len() < 6 {
                return ExitCode::from(2);
            }
            let (m, k, d, a) = (&args[2], &args[3], &args[4], &args[5]);
            match load(file)
                .and_then(|mut c| c.keybind(m, k, d, a).map_err(|e| e.to_string()).map(|_| c))
            {
                Ok(c) => match c.save(file) {
                    Ok(()) => {
                        println!("bound {m}+{k} -> {d} {a}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e),
            }
        }
        "exec" => {
            let Some(cmdline) = args.get(2..) else {
                return ExitCode::from(2);
            };
            let joined = cmdline.join(" ");
            match load(file).and_then(|mut c| {
                c.exec_once(joined.clone())
                    .map_err(|e| e.to_string())
                    .map(|_| c)
            }) {
                Ok(c) => match c.save(file) {
                    Ok(()) => {
                        println!("added exec-once {joined}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e),
            }
        }
        "unbind" => {
            if args.len() < 4 {
                return ExitCode::from(2);
            }
            match load(file) {
                Ok(c) => {
                    let before = c.binds().len();
                    // rebuild without matching binds
                    let keep: Vec<_> = c
                        .binds()
                        .iter()
                        .filter(|b| !(b.mods == args[2] && b.key == args[3]))
                        .cloned()
                        .collect();
                    let mut nc = DesktopConfig::new();
                    for (k, v) in c.general_options() {
                        let _ = nc.general(k, v.clone());
                    }
                    for m in c.monitors() {
                        let _ = nc.monitor(m.clone());
                    }
                    for b in keep {
                        let _ = nc.bind(b);
                    }
                    for e in c.exec_once_commands() {
                        let _ = nc.exec_once(e.clone());
                    }
                    match nc.save(file) {
                        Ok(()) => {
                            println!("removed {} bind(s)", before - nc.binds().len());
                            ExitCode::SUCCESS
                        }
                        Err(e) => fail(e.to_string()),
                    }
                }
                Err(e) => fail(e),
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    }
}
