use super::*;

#[test]
fn targets_parse_and_reject_unknown() {
    assert_eq!(parse_target("vscode").unwrap(), Target::VsCode);
    assert!(parse_target("rm -rf").is_err());
}

#[test]
fn path_is_never_part_of_a_shell_string() {
    let dir = r"C:\dev\a&b; calc";
    for os in ["windows", "macos", "linux"] {
        for t in [Target::Folder, Target::Terminal, Target::VsCode] {
            for a in plan(t, os, dir) {
                // Folder dipakai sebagai current_dir, atau sebagai satu
                // argumen utuh untuk program yang bukan shell.
                if a.program == "cmd" || a.program == "powershell" {
                    assert!(a.in_dir && !a.args.iter().any(|x| x.contains(dir)), "{os} {t:?}");
                }
                assert!(a.args.iter().all(|x| x == dir || !x.contains("calc")));
            }
        }
    }
}

#[test]
fn terminal_scripts_quote_values() {
    let env = vec![("APP_ENV".to_string(), "it's local".to_string()), ("bad name".to_string(), "x".to_string())];
    let ps = ps_script(&env, "Kova: APP_ENV");
    assert!(ps.contains("SetEnvironmentVariable('APP_ENV', 'it''s local', 'Process')"));
    assert!(ps.contains("Remove-Item -LiteralPath $PSCommandPath"));
    let sh = sh_script(&env, "Kova: APP_ENV", "/home/dev/a b");
    assert!(sh.contains("export APP_ENV='it'\\''s local'"));
    assert!(!sh.contains("bad name"));
    assert!(sh.contains("cd -- '/home/dev/a b'"));
}

#[test]
fn wsl_folders_open_inside_the_distro() {
    let wp = crate::wsl::parse(r"\\wsl.localhost\Ubuntu\home\dev\a&b").unwrap();
    let t = plan_wsl(Target::Terminal, &wp).unwrap();
    assert_eq!(t[0].args, ["-d", "Ubuntu", "--cd", "/home/dev/a&b"]);
    assert!(t[0].new_console);
    let v = plan_wsl(Target::VsCode, &wp).unwrap();
    assert_eq!(v[0].program, "code.cmd");
    assert_eq!(v[0].args, ["--remote", "wsl+Ubuntu", "/home/dev/a&b"]);
    assert!(plan_wsl(Target::Folder, &wp).is_none());
}

#[test]
fn windows_terminal_falls_back_to_powershell() {
    let p = plan(Target::Terminal, "windows", r"C:\dev\x");
    assert_eq!(p[0].program, "wt");
    assert_eq!(p[1].program, "powershell");
    assert!(p[1].new_console && p[1].in_dir);
}
