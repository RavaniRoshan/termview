#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u32,
    pub rows: u32,
    /// Reported pixel width of the terminal window, or 0 when unavailable.
    pub xpixel: u32,
    /// Reported pixel height of the terminal window, or 0 when unavailable.
    pub ypixel: u32,
}

impl TerminalSize {
    pub fn fallback() -> Self {
        Self {
            cols: 80,
            rows: 24,
            xpixel: 0,
            ypixel: 0,
        }
    }
}

pub fn terminal_size() -> TerminalSize {
    #[cfg(unix)]
    {
        unsafe {
            for fd in [std::io::stdout().as_raw_fd(), std::io::stderr().as_raw_fd()] {
                let mut ws: libc::winsize = std::mem::zeroed();
                if libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 && ws.ws_row > 0
                {
                    return TerminalSize {
                        cols: ws.ws_col as u32,
                        rows: ws.ws_row as u32,
                        xpixel: ws.ws_xpixel as u32,
                        ypixel: ws.ws_ypixel as u32,
                    };
                }
            }
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{
            CONSOLE_SCREEN_BUFFER_INFO, GetConsoleScreenBufferInfo, GetStdHandle, STD_ERROR_HANDLE,
            STD_OUTPUT_HANDLE,
        };
        unsafe {
            for handle_id in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                let handle = GetStdHandle(handle_id);
                let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
                if GetConsoleScreenBufferInfo(handle, &mut info) != 0 {
                    let cols = (info.srWindow.Right - info.srWindow.Left + 1).max(0) as u32;
                    let rows = (info.srWindow.Bottom - info.srWindow.Top + 1).max(0) as u32;
                    if cols > 0 && rows > 0 {
                        return TerminalSize {
                            cols,
                            rows,
                            xpixel: 0,
                            ypixel: 0,
                        };
                    }
                }
            }
        }
    }
    TerminalSize::fallback()
}

#[cfg(unix)]
use std::os::fd::AsRawFd;
