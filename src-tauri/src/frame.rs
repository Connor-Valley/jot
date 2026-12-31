//! Remembers where the main window was and how big, for the next time Jot opens.

use std::{fs, path::PathBuf};

use tauri::{App, AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use crate::capture::report;

/// Next to the database, as "x y width height".
const FILE: &str = if cfg!(debug_assertions) {
    "window-dev"
} else {
    "window"
};

/// In points, which mean the same on every screen, unlike pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Frame {
    fn parse(text: &str) -> Option<Frame> {
        let numbers: Vec<f64> = text
            .split_whitespace()
            .map(|n| n.parse().ok().filter(|n: &f64| n.is_finite()))
            .collect::<Option<_>>()?;
        match numbers[..] {
            [x, y, width, height] if width > 0.0 && height > 0.0 => Some(Frame {
                x,
                y,
                width,
                height,
            }),
            _ => None,
        }
    }

    /// Whether enough of the window's top edge is on this screen to see it and drag it.
    fn is_reachable(self, screen: Frame) -> bool {
        let visible = (self.x + self.width).min(screen.x + screen.width) - self.x.max(screen.x);
        visible >= 200.0 && self.y >= screen.y - 1.0 && self.y <= screen.y + screen.height - 60.0
    }

    /// The same size in the middle of a screen, or smaller if it doesn't fit.
    fn centered_on(self, screen: Frame) -> Frame {
        let width = self.width.min(screen.width);
        let height = self.height.min(screen.height);
        Frame {
            x: screen.x + (screen.width - width) / 2.0,
            y: screen.y + (screen.height - height) / 2.0,
            width,
            height,
        }
    }
}

fn file(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join(FILE))
}

fn main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)
}

/// Shows the main window where it was last. It starts hidden, so it doesn't jump there.
pub fn setup(app: &App) -> tauri::Result<()> {
    report(restore(app.handle()));
    main(app.handle())?.show()
}

fn restore(app: &AppHandle) -> tauri::Result<()> {
    let Some(frame) = fs::read_to_string(file(app)?)
        .ok()
        .and_then(|text| Frame::parse(&text))
    else {
        return Ok(());
    };
    let window = main(app)?;
    // Without the menu bar and the Dock.
    let screens: Vec<Frame> = window
        .available_monitors()?
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            let position = area.position.to_logical::<f64>(monitor.scale_factor());
            let size = area.size.to_logical::<f64>(monitor.scale_factor());
            Frame {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect();
    let frame = if screens.iter().any(|&screen| frame.is_reachable(screen)) {
        frame
    } else {
        // Its screen is gone. The first one has the menu bar.
        match screens.first() {
            Some(&screen) => frame.centered_on(screen),
            None => return Ok(()),
        }
    };
    window.set_size(LogicalSize::new(frame.width, frame.height))?;
    window.set_position(LogicalPosition::new(frame.x, frame.y))
}

/// Called whenever the window is left, closed, or Jot quits.
pub fn save(app: &AppHandle) -> tauri::Result<()> {
    let window = main(app)?;
    // Full screen is a space of its own, and coming back from it restores the size before.
    if window.is_fullscreen()? || window.is_minimized()? {
        return Ok(());
    }
    let scale = window.scale_factor()?;
    let position = window.outer_position()?.to_logical::<f64>(scale);
    let size = window.inner_size()?.to_logical::<f64>(scale);
    let text = format!(
        "{} {} {} {}",
        position.x, position.y, size.width, size.height
    );
    Ok(fs::write(file(app)?, text)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Frame = Frame {
        x: 0.0,
        y: 33.0,
        width: 1512.0,
        height: 900.0,
    };

    fn frame(text: &str) -> Frame {
        Frame::parse(text).unwrap()
    }

    #[test]
    fn ignores_a_damaged_file() {
        for bad in [
            "",
            "1 2 3",
            "1 2 3 4 5",
            "a b c d",
            "0 0 0 0",
            "NaN 0 10 10",
        ] {
            assert_eq!(Frame::parse(bad), None, "{bad}");
        }
        assert_eq!(frame("0 33 1512 900"), SCREEN);
    }

    #[test]
    fn a_window_stays_where_it_can_be_reached() {
        for ok in [
            "0 33 1512 900",
            "100 100 900 600",
            "1300 800 900 600",
            "-600 40 900 600",
        ] {
            assert!(frame(ok).is_reachable(SCREEN), "{ok}");
        }
        for lost in [
            "1600 100 900 600",
            "-1200 100 900 600",
            "100 -800 900 600",
            "100 920 900 600",
        ] {
            assert!(!frame(lost).is_reachable(SCREEN), "{lost}");
        }
    }

    #[test]
    fn a_lost_window_comes_back_no_bigger_than_the_screen() {
        assert_eq!(frame("3000 0 2560 1400").centered_on(SCREEN), SCREEN);
        let small = frame("3000 0 1000 500").centered_on(SCREEN);
        assert_eq!(small, frame("256 233 1000 500"));
    }
}
