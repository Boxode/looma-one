//! Ejecución del instalador ya verificado, según el sistema.
//!
//! Windows: `.exe` (NSIS) con `/S` o `.msi` con `msiexec /qn`. macOS: copia la `.app` del `.dmg` a Aplicaciones.
//! Linux: copia el AppImage a `~/.local/share/looma/apps` y crea el acceso directo. (`.deb`/`.rpm` necesitan permisos
//! de administrador y no se instalan automáticamente.) Las rutas salen de nuestra carpeta de caché y los nombres ya
//! se validaron: nada de esto recibe texto libre de la interfaz.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Exe,
    Msi,
    Dmg,
    AppImage,
}

pub fn kind_from_name(name: &str) -> Option<Kind> {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".exe") {
        Some(Kind::Exe)
    } else if n.ends_with(".msi") {
        Some(Kind::Msi)
    } else if n.ends_with(".dmg") {
        Some(Kind::Dmg)
    } else if n.ends_with(".appimage") {
        Some(Kind::AppImage)
    } else {
        None
    }
}

/// ¿Este tipo de instalador sirve en este sistema?
pub fn kind_matches_os(kind: Kind, os: &str) -> bool {
    matches!((kind, os), (Kind::Exe | Kind::Msi, "windows") | (Kind::Dmg, "macos") | (Kind::AppImage, "linux"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub program: String,
    pub args: Vec<String>,
}

pub fn windows_plan(kind: Kind, path: &str) -> Option<Plan> {
    match kind {
        Kind::Exe => Some(Plan { program: path.to_string(), args: vec!["/S".into()] }),
        Kind::Msi => Some(Plan { program: "msiexec.exe".into(), args: vec!["/i".into(), path.to_string(), "/qn".into(), "/norestart".into()] }),
        _ => None,
    }
}

/// Error de Windows 740 (ERROR_ELEVATION_REQUIRED): el instalador pide permisos de administrador y no se puede
/// lanzar directamente desde un proceso normal.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const ERROR_ELEVATION_REQUIRED: i32 = 740;

/// Argumentos como una sola línea, con comillas donde haga falta, para relanzar el instalador elevado.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn elevated_arg_line(plan: &Plan) -> String {
    plan.args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ")
}

/// Relanza el instalador pidiendo permisos de administrador (aviso de Windows, UAC). El programa y los argumentos
/// viajan en variables de entorno, nunca dentro del texto del comando. Si la persona rechaza el aviso, sale con 1223.
#[cfg(target_os = "windows")]
fn run_elevated(plan: &Plan, wait: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let script = if wait {
        "try { $p = Start-Process -FilePath $env:LOOMA_INSTALLER -ArgumentList $env:LOOMA_INSTALLER_ARGS -Verb RunAs -Wait -PassThru; exit $p.ExitCode } catch { exit 1223 }"
    } else {
        "try { Start-Process -FilePath $env:LOOMA_INSTALLER -ArgumentList $env:LOOMA_INSTALLER_ARGS -Verb RunAs; exit 0 } catch { exit 1223 }"
    };
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("LOOMA_INSTALLER", &plan.program)
        .env("LOOMA_INSTALLER_ARGS", elevated_arg_line(plan))
        .creation_flags(0x0800_0000);
    let status = cmd.status().map_err(|e| format!("No se pudo pedir permisos de administrador: {e}"))?;
    interpret_windows_exit(status.code())
}

/// Traduce el código de salida de Windows a un resultado.
pub fn interpret_windows_exit(code: Option<i32>) -> Result<(), String> {
    match code {
        Some(0) | Some(3010) | Some(1641) => Ok(()), // 3010/1641: MSI correcto, pide reiniciar
        Some(1602) | Some(1223) => Err("Se canceló la instalación".into()),
        Some(1618) => Err("Ya hay otra instalación en curso en Windows. Espera a que termine e inténtalo de nuevo".into()),
        Some(c) => Err(format!("El instalador terminó con el código {c}. Cierra la app si está abierta e inténtalo de nuevo")),
        None => Err("El instalador se interrumpió".into()),
    }
}

/// Para actualizar Looma One misma: en Windows el instalador se lanza SIN esperarlo (Looma One se cierra enseguida para
/// que pueda reemplazar sus archivos). En macOS y Linux se copia como cualquier otra app.
pub fn run_installer_detached(path: &Path, kind: Kind, product: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = product;
        let plan = windows_plan(kind, &path.to_string_lossy()).ok_or("Tipo de instalador no válido para Windows")?;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: sigue vivo aunque Looma One se cierre.
        match std::process::Command::new(&plan.program).args(&plan.args).creation_flags(0x0000_0208).spawn() {
            Ok(_) => Ok(()),
            Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => run_elevated(&plan, false),
            Err(e) => Err(format!("No se pudo iniciar el instalador: {e}")),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        run_installer(path, kind, product)
    }
}

#[cfg(target_os = "windows")]
pub fn run_installer(path: &Path, kind: Kind, _product: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let plan = windows_plan(kind, &path.to_string_lossy()).ok_or("Tipo de instalador no válido para Windows")?;
    match std::process::Command::new(&plan.program).args(&plan.args).creation_flags(0x0800_0000).status() {
        Ok(status) => interpret_windows_exit(status.code()),
        // El instalador pide administrador (por ejemplo, instalación para todo el equipo): se relanza con el aviso de Windows.
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => run_elevated(&plan, true),
        Err(e) => Err(format!("No se pudo iniciar el instalador: {e}")),
    }
}

#[cfg(target_os = "macos")]
pub fn run_installer(path: &Path, kind: Kind, product: &str) -> Result<(), String> {
    use std::process::Command;
    if kind != Kind::Dmg {
        return Err("Tipo de instalador no válido para macOS".into());
    }
    let mount = std::env::temp_dir().join(format!("looma-one-mnt-{}", std::process::id()));
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    let attach = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noverify", "-mountpoint"])
        .arg(&mount)
        .arg(path)
        .output()
        .map_err(|e| format!("No se pudo abrir la imagen de disco: {e}"))?;
    if !attach.status.success() {
        let _ = std::fs::remove_dir_all(&mount);
        return Err("No se pudo abrir la imagen de disco".into());
    }
    let result = (|| -> Result<(), String> {
        let app_name = format!("{product}.app");
        let src = mount.join(&app_name);
        if !src.exists() {
            return Err(format!("La imagen de disco no contiene {app_name}"));
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let system = Path::new("/Applications");
        let dest_dir = if std::fs::metadata(system).map(|m| !m.permissions().readonly()).unwrap_or(false) && std::fs::File::create(system.join(".looma-write-test")).is_ok() {
            let _ = std::fs::remove_file(system.join(".looma-write-test"));
            system.to_path_buf()
        } else {
            let d = Path::new(&home).join("Applications");
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            d
        };
        let dest = dest_dir.join(&app_name);
        if dest.exists() {
            std::fs::remove_dir_all(&dest).map_err(|e| format!("No se pudo reemplazar la versión instalada: {e}"))?;
        }
        let ok = Command::new("ditto").arg(&src).arg(&dest).status().map(|s| s.success()).unwrap_or(false);
        if ok { Ok(()) } else { Err("No se pudo copiar la aplicación".into()) }
    })();
    let _ = Command::new("hdiutil").args(["detach", "-force"]).arg(&mount).output();
    let _ = std::fs::remove_dir_all(&mount);
    result
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
pub fn run_installer(path: &Path, kind: Kind, product: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    if kind != Kind::AppImage {
        return Err("En Linux solo se instalan AppImage automáticamente".into());
    }
    let home = std::env::var("HOME").map_err(|_| "No se encontró la carpeta personal".to_string())?;
    let pkg = product.to_lowercase().replace(' ', "-");
    let apps = Path::new(&home).join(".local/share/looma/apps");
    let desktops = Path::new(&home).join(".local/share/applications");
    std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&desktops).map_err(|e| e.to_string())?;
    let target = apps.join(format!("{pkg}.AppImage"));
    let tmp = apps.join(format!("{pkg}.AppImage.new"));
    std::fs::copy(path, &tmp).map_err(|e| format!("No se pudo copiar el AppImage: {e}"))?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    let entry = format!("[Desktop Entry]\nType=Application\nName={product}\nExec={}\nCategories=Office;\nTerminal=false\n", target.display());
    std::fs::write(desktops.join(format!("{pkg}.desktop")), entry).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_the_elevated_arguments_with_spaces() {
        let msi = windows_plan(Kind::Msi, "C:\\Users\\Ana Pérez\\x.msi").unwrap();
        assert_eq!(elevated_arg_line(&msi), "/i \"C:\\Users\\Ana Pérez\\x.msi\" /qn /norestart");
        let exe = windows_plan(Kind::Exe, "C:\\x.exe").unwrap();
        assert_eq!(elevated_arg_line(&exe), "/S");
    }

    #[test]
    fn detects_the_installer_kind() {
        assert_eq!(kind_from_name("Looma.Docs_0.1.0_x64-setup.exe"), Some(Kind::Exe));
        assert_eq!(kind_from_name("Looma.Docs_0.1.0_x64_en-US.MSI"), Some(Kind::Msi));
        assert_eq!(kind_from_name("Looma.Docs_0.1.0_universal.dmg"), Some(Kind::Dmg));
        assert_eq!(kind_from_name("Looma.Docs_0.1.0_amd64.AppImage"), Some(Kind::AppImage));
        for no in ["x.deb", "x.rpm", "x.zip", "x", "exe", "x.exe.txt"] {
            assert_eq!(kind_from_name(no), None, "{no}");
        }
    }

    #[test]
    fn kinds_only_run_on_their_own_system() {
        assert!(kind_matches_os(Kind::Exe, "windows") && kind_matches_os(Kind::Msi, "windows"));
        assert!(kind_matches_os(Kind::Dmg, "macos") && kind_matches_os(Kind::AppImage, "linux"));
        assert!(!kind_matches_os(Kind::Exe, "linux") && !kind_matches_os(Kind::Dmg, "windows") && !kind_matches_os(Kind::AppImage, "macos"));
    }

    #[test]
    fn windows_commands_are_silent() {
        assert_eq!(windows_plan(Kind::Exe, r"C:\c\a.exe"), Some(Plan { program: r"C:\c\a.exe".into(), args: vec!["/S".into()] }));
        let msi = windows_plan(Kind::Msi, r"C:\c\a.msi").unwrap();
        assert_eq!((msi.program.as_str(), msi.args.join(" ")), ("msiexec.exe", r"/i C:\c\a.msi /qn /norestart".to_string()));
        assert_eq!(windows_plan(Kind::Dmg, "x"), None);
    }

    #[test]
    fn exit_codes_are_explained() {
        assert!(interpret_windows_exit(Some(0)).is_ok() && interpret_windows_exit(Some(3010)).is_ok());
        assert!(interpret_windows_exit(Some(1602)).unwrap_err().contains("canceló"));
        assert!(interpret_windows_exit(Some(1223)).unwrap_err().contains("canceló"));
        assert!(interpret_windows_exit(Some(1618)).unwrap_err().contains("otra instalación"));
        assert!(interpret_windows_exit(Some(5)).unwrap_err().contains("código 5"));
        assert!(interpret_windows_exit(None).is_err());
    }
}
