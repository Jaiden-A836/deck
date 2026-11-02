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
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let caps = Caps::detect(picker.protocol_type(), mouse);
    let mut app = App::new(editor, picker, caps);
    let result = event_loop(&mut terminal, &mut app);
    input::save_on_quit(&mut app);
    restore(&mut terminal);
    result
}

fn event_loop(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> Result<()> {
    let mut refresh = true;
    loop {
        if refresh {
            terminal.draw(|frame| ui::draw(frame, app))?;
            refresh = false;
        }
        if app.quit {
            break;
        }
        if event::poll(Duration::from_millis(200))? {
            input::on_event(app, event::read()?);
            refresh = true;
        } else if app.editor.dirty {
            let status = app.status.clone();
            input::maybe_autosave(app);
            refresh = app.status != status;
        }
    }
    Ok(())
}

fn restore(terminal: &mut Terminal<CrosstermBackend<Stdout>>) {
    let _ = disable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    );
    let _ = terminal.show_cursor();
    let _ = terminal.backend_mut().flush();
}
