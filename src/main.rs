use std::io;
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use devbook_tui::app::App;
use devbook_tui::config::Config;
use devbook_tui::ui;

fn main() -> anyhow::Result<()> {
    let config = Config::from_env_and_args();
    let mut app = App::new(config);

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal, &mut app);

    // Always restore terminal state
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    Ok(())
}

fn handle_term_event(event: Event, app: &mut App) -> bool {
    match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => {
            app.handle_key(key.code);
            true
        }
        Event::Resize(_, _) => true,
        _ => false,
    }
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    let mut needs_redraw = true;

    loop {
        // Handle pending external editor request
        if let Some((_, path)) = &app.pending_editor {
            let path_clone = path.clone();
            // Suspend TUI
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
            terminal.show_cursor()?;

            let editor = std::env::var("EDITOR")
                .or_else(|_| std::env::var("VISUAL"))
                .unwrap_or_else(|_| "nano".to_string());

            let _ = std::process::Command::new(editor).arg(&path_clone).status();

            // Resume TUI
            enable_raw_mode()?;
            execute!(io::stdout(), EnterAlternateScreen)?;
            terminal.clear()?;

            app.complete_external_editor()?;
            needs_redraw = true;
        }

        if needs_redraw {
            terminal.draw(|f| ui::render(f, app))?;
            needs_redraw = false;
        }

        if app.should_quit {
            return Ok(());
        }

        if handle_term_event(event::read()?, app) {
            needs_redraw = true;
        }

        // Drain any immediately queued events so rapid key repeats or resize bursts
        // coalesce into a single render pass.
        while !app.should_quit && app.pending_editor.is_none() && event::poll(Duration::ZERO)? {
            if handle_term_event(event::read()?, app) {
                needs_redraw = true;
            }
        }
    }
}
