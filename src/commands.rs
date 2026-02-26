use std::collections::HashMap;

use crate::editor::Editor;

pub type CommandResult = Result<(), String>;

pub trait CommandHandler: Send + Sync {
    fn run(&self, editor: &mut Editor, argv: &[String]) -> CommandResult;
}

impl<F> CommandHandler for F
where
    F: Fn(&mut Editor, &[String]) -> CommandResult + Send + Sync,
{
    fn run(&self, editor: &mut Editor, argv: &[String]) -> CommandResult {
        (self)(editor, argv)
    }
}

#[derive(Default)]
pub struct CommandRegistry {
    handlers: HashMap<String, Box<dyn CommandHandler>>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<H>(&mut self, id: impl Into<String>, handler: H)
    where
        H: CommandHandler + 'static,
    {
        self.handlers.insert(id.into(), Box::new(handler));
    }

    pub fn run(&self, id: &str, editor: &mut Editor, argv: &[String]) -> CommandResult {
        let Some(handler) = self.handlers.get(id) else {
            return Err(format!("unknown command: {id}"));
        };
        handler.run(editor, argv)
    }
}
