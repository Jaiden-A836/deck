//! Crossterm event loop. Capability probes run after the alternate screen is active.

use std::io::{self, stdout, Stdout, Write};
use std::time::Duration;

use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use ratatui_image::picker::Picker;

use crate::editor::Editor;
use crate::error::{Error, Result};
use crate::term::app::App;
use crate::term::caps::Caps;
use crate::term::{input, ui};

/// Standard output with Kitty graphics replies silenced, so they are not read as key presses.
type Output = forge_ui::QuietKitty<Stdout>;

pub fn start(editor: Editor) -> Result<()> {
    if !io::IsTerminal::is_terminal(&stdout()) {
        return Err(Error::Format(
            "stdout is not a terminal; use an export flag to render without a TUI".into(),
        ));
    }
    let mut stdout = stdout();
    enable_raw_mode()?;
    let mouse = execute!(stdout, EnterAlternateScreen, EnableMouseCapture).is_ok();
    if !mouse {
        execute!(stdout, EnterAlternateScreen)?;
    }
    let backend = CrosstermBackend::new(forge_ui::QuietKitty::new(stdout));
    let mut terminal = Terminal::new(backend)?;
    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let caps = Caps::detect(picker.protocol_type(), mouse);
    let mut app = App::new(editor, picker, caps);
    let result = event_loop(&mut terminal, &mut app);
    input::save_on_quit(&mut app);
    restore(&mut terminal);
    result
}

fn event_loop(terminal: &mut Terminal<CrosstermBackend<Output>>, app: &mut App) -> Result<()> {
    let mut refresh = true;
    loop {
        if refresh {
            terminal.draw(|frame| ui::draw(frame, app))?;
        }
        if app.quit {
            break;
        }
        refresh = if event::poll(idle_timeout(app))? {
            input::on_event(app, event::read()?);
            true
        } else {
            input::maybe_autosave(app)
        };
    }
    Ok(())
}

fn idle_timeout(app: &App) -> Duration {
    if !app.editor.dirty {
        return Duration::from_secs(60);
    }
    match app.autosaved {
        Some(instant) => Duration::from_secs(2)
            .saturating_sub(instant.elapsed())
            .max(Duration::from_millis(16)),
        None => Duration::from_millis(16),
    }
}

fn restore(terminal: &mut Terminal<CrosstermBackend<Output>>) {
    let _ = disable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    );
    let _ = terminal.show_cursor();
    let _ = terminal.backend_mut().flush();
}
