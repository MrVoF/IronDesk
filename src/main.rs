//! IronDesk Windows control plugin.
//!
//! The process speaks newline-delimited JSON (JSONL): one request per line and
//! one response per line.  The protocol is intentionally explicit and avoids
//! arbitrary code execution.  Build this crate on Windows for the full API.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use thiserror::Error;

#[derive(Debug, Deserialize)]
struct Request {
    id: Option<Value>,
    command: String,
    #[serde(default)]
    args: Value,
}

#[derive(Debug, Serialize)]
struct Response {
    id: Option<Value>,
    ok: bool,
    result: Option<Value>,
    error: Option<String>,
}

#[derive(Debug, Error)]
enum PluginError {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("invalid arguments: {0}")]
    InvalidArgs(String),
    #[error("Windows API error: {0}")]
    Windows(String),
    #[error("unsupported platform: {0}")]
    Unsupported(String),
}

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let response = match line {
            Ok(line) if line.trim().is_empty() => continue,
            Ok(line) => match serde_json::from_str::<Request>(&line) {
                Ok(request) => dispatch(request),
                Err(error) => Response {
                    id: None,
                    ok: false,
                    result: None,
                    error: Some(format!("invalid JSON: {error}")),
                },
            },
            Err(error) => Response {
                id: None,
                ok: false,
                result: None,
                error: Some(error.to_string()),
            },
        };
        serde_json::to_writer(&mut stdout, &response).expect("write response");
        stdout.write_all(b"\n").expect("write newline");
        stdout.flush().expect("flush response");
    }
}

fn dispatch(request: Request) -> Response {
    let id = request.id.clone();
    match handle(&request.command, &request.args) {
        Ok(result) => Response {
            id,
            ok: true,
            result: Some(result),
            error: None,
        },
        Err(error) => Response {
            id,
            ok: false,
            result: None,
            error: Some(error.to_string()),
        },
    }
}

fn handle(command: &str, args: &Value) -> Result<Value, PluginError> {
    match command {
        "capabilities" => Ok(json!({
            "protocol": "jsonl-v1",
            "platform": std::env::consts::OS,
            "commands": [
                "capabilities", "system_info", "list_windows", "foreground_window",
                "launch", "kill_process", "send_keys", "mouse_move", "mouse_click",
                "clipboard_get", "clipboard_set", "registry_get", "registry_set",
                "screenshot", "set_foreground_window"
            ],
            "safety": "No shell eval; process termination, input injection and registry writes are explicit commands."
        })),
        "system_info" => platform::system_info(),
        "list_windows" => platform::list_windows(),
        "foreground_window" => platform::foreground_window(),
        "launch" => platform::launch(args),
        "kill_process" => platform::kill_process(args),
        "send_keys" => platform::send_keys(args),
        "mouse_move" => platform::mouse_move(args),
        "mouse_click" => platform::mouse_click(args),
        "clipboard_get" => platform::clipboard_get(),
        "clipboard_set" => platform::clipboard_set(args),
        "registry_get" => platform::registry_get(args),
        "registry_set" => platform::registry_set(args),
        "screenshot" => platform::screenshot(args),
        "set_foreground_window" => platform::set_foreground_window(args),
        _ => Err(PluginError::UnknownCommand(command.to_owned())),
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    fn unsupported(name: &str) -> Result<Value, PluginError> {
        Err(PluginError::Unsupported(format!("{name} requires Windows")))
    }
    pub fn system_info() -> Result<Value, PluginError> {
        unsupported("system_info")
    }
    pub fn list_windows() -> Result<Value, PluginError> {
        unsupported("list_windows")
    }
    pub fn foreground_window() -> Result<Value, PluginError> {
        unsupported("foreground_window")
    }
    pub fn launch(_: &Value) -> Result<Value, PluginError> {
        unsupported("launch")
    }
    pub fn kill_process(_: &Value) -> Result<Value, PluginError> {
        unsupported("kill_process")
    }
    pub fn send_keys(_: &Value) -> Result<Value, PluginError> {
        unsupported("send_keys")
    }
    pub fn mouse_move(_: &Value) -> Result<Value, PluginError> {
        unsupported("mouse_move")
    }
    pub fn mouse_click(_: &Value) -> Result<Value, PluginError> {
        unsupported("mouse_click")
    }
    pub fn clipboard_get() -> Result<Value, PluginError> {
        unsupported("clipboard_get")
    }
    pub fn clipboard_set(_: &Value) -> Result<Value, PluginError> {
        unsupported("clipboard_set")
    }
    pub fn registry_get(_: &Value) -> Result<Value, PluginError> {
        unsupported("registry_get")
    }
    pub fn registry_set(_: &Value) -> Result<Value, PluginError> {
        unsupported("registry_set")
    }
    pub fn screenshot(_: &Value) -> Result<Value, PluginError> {
        unsupported("screenshot")
    }
    pub fn set_foreground_window(_: &Value) -> Result<Value, PluginError> {
        unsupported("set_foreground_window")
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsStr;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::SystemInformation::{GetNativeSystemInfo, SYSTEM_INFO};
    use windows::Win32::System::Threading::{
        CreateProcessW, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        mouse_event, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
        SetForegroundWindow, ShowWindow, SW_SHOW,
    };

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(once(0)).collect()
    }
    fn last_error(context: &str) -> PluginError {
        PluginError::Windows(format!("{context}: Windows error code {}", unsafe {
            windows::Win32::Foundation::GetLastError().0
        }))
    }
    fn arg_str(args: &Value, key: &str) -> Result<String, PluginError> {
        args.get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| PluginError::InvalidArgs(format!("'{key}' must be a string")))
    }
    fn arg_u32(args: &Value, key: &str) -> Result<u32, PluginError> {
        args.get(key)
            .and_then(Value::as_u64)
            .map(|x| x as u32)
            .ok_or_else(|| PluginError::InvalidArgs(format!("'{key}' must be an integer")))
    }

    pub fn system_info() -> Result<Value, PluginError> {
        let mut info = SYSTEM_INFO::default();
        unsafe {
            GetNativeSystemInfo(&mut info);
        }
        let architecture = unsafe { info.Anonymous.Anonymous.wProcessorArchitecture.0 };
        Ok(
            json!({"page_size": info.dwPageSize, "processor_count": info.dwNumberOfProcessors, "architecture": architecture}),
        )
    }

    pub fn list_windows() -> Result<Value, PluginError> {
        unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
            let windows = &mut *(lparam.0 as *mut Vec<Value>);
            if IsWindowVisible(hwnd).as_bool() {
                let len = GetWindowTextLengthW(hwnd);
                let mut title = vec![0u16; (len + 1) as usize];
                let written = GetWindowTextW(hwnd, &mut title);
                let text = String::from_utf16_lossy(&title[..written as usize]);
                windows.push(json!({"hwnd": hwnd.0 as isize, "title": text, "visible": true}));
            }
            windows::core::BOOL(1)
        }
        let mut result = Vec::new();
        unsafe {
            EnumWindows(Some(callback), LPARAM(&mut result as *mut _ as isize))
                .map_err(|_| last_error("EnumWindows"))?;
        }
        Ok(Value::Array(result))
    }

    pub fn foreground_window() -> Result<Value, PluginError> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return Ok(Value::Null);
        }
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        let mut buf = vec![0u16; (len + 1) as usize];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        Ok(json!({"hwnd": hwnd.0 as isize, "title": String::from_utf16_lossy(&buf[..n as usize])}))
    }

    pub fn launch(args: &Value) -> Result<Value, PluginError> {
        let command = arg_str(args, "command")?;
        let mut cmd = wide(&command);
        let si = windows::Win32::System::Threading::STARTUPINFOW {
            cb: std::mem::size_of::<windows::Win32::System::Threading::STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut pi = windows::Win32::System::Threading::PROCESS_INFORMATION::default();
        unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(cmd.as_mut_ptr())),
                None,
                None,
                false,
                Default::default(),
                None,
                None,
                &si,
                &mut pi,
            )
            .map_err(|_| last_error("CreateProcessW"))?;
            CloseHandle(pi.hThread).ok();
            CloseHandle(pi.hProcess).ok();
        }
        Ok(json!({"pid": pi.dwProcessId}))
    }

    pub fn kill_process(args: &Value) -> Result<Value, PluginError> {
        let pid = arg_u32(args, "pid")?;
        let handle = unsafe {
            OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            )
            .map_err(|_| last_error("OpenProcess"))?
        };
        unsafe {
            TerminateProcess(handle, arg_u32(args, "exit_code").unwrap_or(1))
                .map_err(|_| last_error("TerminateProcess"))?;
            CloseHandle(handle).ok();
        }
        Ok(json!({"pid": pid, "terminated": true}))
    }

    pub fn send_keys(args: &Value) -> Result<Value, PluginError> {
        let keys = args
            .get("virtual_keys")
            .and_then(Value::as_array)
            .ok_or_else(|| PluginError::InvalidArgs("'virtual_keys' must be an array".into()))?;
        let mut inputs = Vec::with_capacity(keys.len() * 2);
        for key in keys {
            let vk = key
                .as_u64()
                .ok_or_else(|| PluginError::InvalidArgs("virtual key must be integer".into()))?
                as u16;
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                        ..Default::default()
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            });
        }
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        Ok(json!({"sent": sent}))
    }
    pub fn mouse_move(args: &Value) -> Result<Value, PluginError> {
        let x = arg_u32(args, "x")?;
        let y = arg_u32(args, "y")?;
        let x =
            i32::try_from(x).map_err(|_| PluginError::InvalidArgs("'x' must fit i32".into()))?;
        let y =
            i32::try_from(y).map_err(|_| PluginError::InvalidArgs("'y' must fit i32".into()))?;
        unsafe {
            mouse_event(MOUSEEVENTF_MOVE, x, y, 0, 0);
        }
        Ok(json!({"x": x, "y": y}))
    }
    pub fn mouse_click(args: &Value) -> Result<Value, PluginError> {
        let button = args.get("button").and_then(Value::as_str).unwrap_or("left");
        if button != "left" {
            return Err(PluginError::InvalidArgs(
                "only left click is enabled in v1".into(),
            ));
        }
        unsafe {
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        }
        Ok(json!({"button": button}))
    }
    pub fn clipboard_get() -> Result<Value, PluginError> {
        Err(PluginError::Unsupported("clipboard_get is not enabled until the GlobalLock/clipboard ownership policy is configured".into()))
    }
    pub fn clipboard_set(_: &Value) -> Result<Value, PluginError> {
        Err(PluginError::Unsupported(
            "clipboard_set requires a dedicated GlobalAlloc implementation in v1".into(),
        ))
    }
    pub fn registry_get(_: &Value) -> Result<Value, PluginError> {
        Err(PluginError::Unsupported(
            "registry_get is reserved for v2 policy review".into(),
        ))
    }
    pub fn registry_set(_: &Value) -> Result<Value, PluginError> {
        Err(PluginError::Unsupported(
            "registry_set is reserved for v2 policy review".into(),
        ))
    }
    pub fn screenshot(_: &Value) -> Result<Value, PluginError> {
        Err(PluginError::Unsupported(
            "screenshot requires image encoding support; use GDI capture extension in v2".into(),
        ))
    }
    pub fn set_foreground_window(args: &Value) -> Result<Value, PluginError> {
        let hwnd = args
            .get("hwnd")
            .and_then(Value::as_i64)
            .ok_or_else(|| PluginError::InvalidArgs("'hwnd' must be integer".into()))?;
        let handle = HWND(hwnd as usize as *mut std::ffi::c_void);
        unsafe {
            let _ = ShowWindow(handle, SW_SHOW);
            if !SetForegroundWindow(handle).as_bool() {
                return Err(last_error("SetForegroundWindow"));
            }
        }
        Ok(json!({"hwnd": hwnd, "foreground": true}))
    }
}
