//! 系统登录自启项管理。仅在用户在设置中主动切换时写入。
use super::*;
use auto_launch::{AutoLaunch, AutoLaunchBuilder};

const AUTOSTART: &str = "--autostarted";
const DEBUG_AUTOSTART_NOTICE: &str = "开发构建不会写入系统登录项，请使用正式安装包测试开机自启。";

fn apply_autostart(
    debug_build: bool,
    next: bool,
    write: impl FnOnce(bool) -> Result<bool, String>,
) -> Result<bool, String> {
    if debug_build {
        return Err(DEBUG_AUTOSTART_NOTICE.to_owned());
    }
    let actual = write(next)?;
    if actual != next {
        return Err("系统未应用更改，请检查登录项权限".to_owned());
    }
    Ok(actual)
}

fn hidden(tray: bool, login: bool, silent: bool) -> bool {
    tray || login && silent
}
pub fn tray_only(s: Studio) -> bool {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    hidden(
        args.iter().any(|a| a == "--tray"),
        args.iter().any(|a| a == AUTOSTART),
        s.prefs.with_untracked(|p| p.silent_start),
    )
}

fn launcher() -> Result<AutoLaunch, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = path.to_str().ok_or("程序路径无法用于开机自启")?;
    // auto-launch 0.5 直接拼接 Windows 命令行，macOS 则将路径原样写入 plist。
    #[cfg(windows)]
    let path = &format!("\"{path}\"");
    #[cfg(target_os = "macos")]
    if path.contains(['&', '<', '>']) {
        return Err("程序路径包含登录项不支持的字符".into());
    }
    AutoLaunchBuilder::new()
        .set_app_name(crate::identity::AUTOSTART_APP_NAME)
        .set_app_path(path)
        .set_use_launch_agent(true)
        .set_args(&[AUTOSTART])
        .build()
        .map_err(|e| e.to_string())
}

pub fn panel(s: Studio, pro: bool) -> View {
    let t = theme();
    let status = if s.preview {
        #[cfg(windows)]
        let enabled = std::env::args_os().nth(11).is_some_and(|a| a == "startup");
        #[cfg(not(windows))]
        let enabled = false;
        Ok(enabled)
    } else {
        launcher().and_then(|app| app.is_enabled().map_err(|e| e.to_string()))
    };
    let enabled = signal(status.as_ref().copied().unwrap_or(false));
    let error = signal(
        status
            .as_ref()
            .err()
            .map(|e| format!("读取启动设置失败：{e}"))
            .unwrap_or_default(),
    );
    let label = if pro {
        "开机自启"
    } else {
        "开机自动启动"
    };
    let silent = if pro {
        "静默启动"
    } else {
        "静默启动到托盘"
    };
    view()
        .flex_col()
        .child(
            group(if pro { "启动设置" } else { "启动" })
                .pt(px(if pro { 5. } else { 26. }))
                .pb(px(10.)),
        )
        .child(row_hint(
            label,
            "登录系统后自动运行本程序。",
            switch(
                label,
                move || enabled.get(),
                move || {
                    if s.preview {
                        return;
                    }
                    let next = !enabled.get_untracked();
                    let debug_build = cfg!(all(debug_assertions, not(test)));
                    let result = apply_autostart(debug_build, next, |target| {
                        launcher().and_then(|app| {
                            let write = if target { app.enable() } else { app.disable() };
                            let actual = app.is_enabled().map_err(|e| e.to_string())?;
                            enabled.set(actual);
                            write.map_err(|e| e.to_string())?;
                            Ok(actual)
                        })
                    });
                    error.set(match result {
                        Ok(actual) => {
                            enabled.set(actual);
                            String::new()
                        }
                        Err(e) if debug_build => e,
                        Err(e) => format!("保存启动设置失败：{e}"),
                    })
                },
            ),
        ))
        .child(dynamic(move || {
            let on = enabled.get();
            if !pro && !on {
                return view();
            }
            row_hint(
                silent,
                "仅开机自启时生效：启动后不弹出窗口，直接驻留托盘。",
                switch(
                    silent,
                    move || s.prefs.with(|p| p.silent_start),
                    move || s.prefs.update(|p| p.silent_start = !p.silent_start),
                )
                .disabled(!on),
            )
            .opacity(if on { 1_f32 } else { 0.6 })
        }))
        .child(dynamic(move || {
            if error.get().is_empty() {
                view()
            } else {
                view().child(line(error.get(), 12., t.err))
            }
        }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silent_only_applies_to_login_launch() {
        assert!(!hidden(false, false, true));
        assert!(!hidden(false, true, false));
        assert!(hidden(false, true, true));
        assert!(hidden(true, false, false));
    }

    #[test]
    fn debug_build_skips_os_autostart_writes() {
        let mut called = false;
        let err = apply_autostart(true, true, |_| {
            called = true;
            Ok(true)
        })
        .unwrap_err();
        assert!(!called);
        assert_eq!(err, DEBUG_AUTOSTART_NOTICE);

        assert_eq!(apply_autostart(false, true, |target| Ok(target)), Ok(true));
        assert!(apply_autostart(false, true, |_| Ok(false)).is_err());
    }
}
